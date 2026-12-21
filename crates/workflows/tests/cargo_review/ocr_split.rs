// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ownership and decisions after a chronological split of one saved draft.

use super::{At, fixture, integrity};
use tallyline_adapter_files::api as files;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::{ObservationAgeSettings, Timestamp};
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{
    OcrDecision, OcrDifference, OcrDraftError, OcrMergePlan, PanelCopyFailure, ScrollCoverage,
    ScrollGap,
};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__split_keeps_original_cards_and_places_each_decision_once_after_restart()
-> Result<(), String> {
    integrity::with_stored(|path, store, id| {
        let initial = store.open_ocr(id).unwrap().unwrap();
        let now = At(Timestamp::from_seconds(4601));
        let price = "2700.5".parse().unwrap();
        let edited = store
            .apply_ocr_decision(
                &initial,
                OcrDecision::CorrectPrice(fixture::IRON, Some(price)),
                &now,
            )
            .unwrap();
        let row = edited.choices.get(&fixture::IRON).unwrap();
        let top = *row
            .sources
            .iter()
            .find(|source| source.capture == fixture::capture(2))
            .unwrap();
        let selected = if row.stock.and_then(|field| field.source) == Some(top) {
            edited
        } else {
            store
                .apply_ocr_decision(&edited, OcrDecision::ChooseStock(fixture::IRON, top), &now)
                .unwrap()
        };
        let shown = store
            .apply_ocr_decision(
                &selected,
                OcrDecision::ConfirmAge(ObservationAgeSettings::baseline()),
                &now,
            )
            .unwrap();
        let read = |page: &_| files::read_ocr_panels(path, page);
        assert!(matches!(
            store.split_ocr(&initial, 1, read, &now),
            Err(OcrDraftError::Conflict)
        ));
        let new_id = store.split_ocr(&shown, 1, read, &now).unwrap();
        let mut other = SqliteReferenceCache::open(path.join("test.db")).unwrap();
        assert_eq!(other.ocr_drafts().unwrap(), [new_id, id]);
        let [first, second] = other.open_ocr_pair(id, new_id).unwrap();
        assert_eq!(first.review.revision, shown.review.revision + 1);
        assert_eq!(second.review.revision, first.review.revision);
        assert_eq!(first.created_at, shown.created_at);
        assert_eq!(second.created_at, now.0);
        assert_eq!(
            first.findings.scroll,
            ScrollCoverage::Gaps(vec![ScrollGap::Before(fixture::capture(1))])
        );
        assert_eq!(
            second.findings.scroll,
            ScrollCoverage::Gaps(vec![ScrollGap::After(fixture::capture(2))])
        );
        for (part, seed) in [(&first, 1), (&second, 2)] {
            assert!(part.review.age.is_none());
            assert!(!part.findings.full_coverage);
            assert_eq!(part.pages.len(), 1);
            let page = part.pages.first().unwrap();
            let original = shown
                .pages
                .iter()
                .find(|page| page.image.origin().id == fixture::capture(seed))
                .unwrap();
            assert_eq!(page.digest, original.digest);
            assert_eq!(page.cards, original.cards);
            assert_eq!(read(page).unwrap(), read(original).unwrap());
            assert_eq!(part.choices.get(&fixture::IRON).unwrap().sources.len(), 1);
        }
        let left = first.choices.get(&fixture::IRON).unwrap();
        let right = second.choices.get(&fixture::IRON).unwrap();
        assert_eq!(left.price.unwrap().value, price);
        assert!(right.price.is_none());
        assert!(left.stock.is_none());
        assert_eq!(right.stock.unwrap().source, Some(top));
        assert!(right.stock.unwrap().value.is_zero());
        assert!(matches!(
            store.split_ocr(&shown, 1, read, &now),
            Err(OcrDraftError::Conflict)
        ));
    })
}

#[test]
fn an_invalid_cut_missing_pair_expired_report_or_interrupted_move_keeps_both_pages()
-> Result<(), String> {
    integrity::with_stored(|path, store, id| {
        let shown = store.open_ocr(id).unwrap().unwrap();
        let read = |page: &_| files::read_ocr_panels(path, page);
        let now = At(fixture::NOW);
        for keep in [0, 2, usize::MAX] {
            assert!(matches!(
                store.split_ocr(&shown, keep, read, &now),
                Err(OcrDraftError::Invalid)
            ));
        }
        assert!(matches!(
            store.split_ocr(&shown, 1, read, &At(Timestamp::from_seconds(87401))),
            Err(OcrDraftError::Invalid)
        ));
        assert!(matches!(
            store.split_ocr(&shown, 1, |_| Err(PanelCopyFailure::MissingOrChanged), &now),
            Err(OcrDraftError::Evidence(PanelCopyFailure::MissingOrChanged))
        ));
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        db.execute_batch(
            "CREATE TRIGGER stop_split AFTER UPDATE OF report_id ON ocr_pages
            WHEN NEW.report_id<>OLD.report_id BEGIN SELECT RAISE(ABORT,'stop'); END;",
        )
        .unwrap();
        assert!(matches!(
            store.split_ocr(&shown, 1, read, &now),
            Err(OcrDraftError::Unavailable)
        ));
        assert_eq!(store.ocr_drafts().unwrap(), [id]);
        let unchanged = store.open_ocr(id).unwrap().unwrap();
        assert_eq!(shown.review, unchanged.review);
        assert_eq!(shown.choices, unchanged.choices);
        assert_eq!(unchanged.pages.len(), 2);
    })
}

#[test]
fn a_concurrent_edit_during_measurement_prevents_the_move() -> Result<(), String> {
    integrity::with_stored(|path, store, id| {
        let shown = store.open_ocr(id).unwrap().unwrap();
        let now = At(fixture::NOW);
        let price = "3100".parse().unwrap();
        let mut writer = Some(SqliteReferenceCache::open(path.join("test.db")).unwrap());
        let result = store.split_ocr(
            &shown,
            1,
            |page| {
                if let Some(mut other) = writer.take() {
                    other
                        .apply_ocr_decision(
                            &shown,
                            OcrDecision::CorrectPrice(fixture::IRON, Some(price)),
                            &now,
                        )
                        .unwrap();
                }
                files::read_ocr_panels(path, page)
            },
            &now,
        );
        assert!(matches!(result, Err(OcrDraftError::Conflict)));
        assert!(writer.is_none());
        assert_eq!(store.ocr_drafts().unwrap(), [id]);
        let current = store.open_ocr(id).unwrap().unwrap();
        assert_eq!(current.pages.len(), 2);
        assert_eq!(
            current
                .choices
                .get(&fixture::IRON)
                .unwrap()
                .price
                .unwrap()
                .value,
            price
        );
    })
}

#[test]
fn the_later_part_retains_a_time_correction_and_the_matching_major_confirmation()
-> Result<(), String> {
    integrity::with_stored(|path, store, id| {
        let initial = store.open_ocr(id).unwrap().unwrap();
        let now = At(Timestamp::from_seconds(1100));
        let earlier = Timestamp::from_seconds(999);
        let adjusted = store
            .apply_ocr_decision(&initial, OcrDecision::ObserveEarlier(earlier), &now)
            .unwrap();
        let row = adjusted.choices.get(&fixture::IRON).unwrap();
        let source = *row
            .sources
            .iter()
            .find(|source| source.capture == fixture::capture(2))
            .unwrap();
        let selected = if row.stock.and_then(|field| field.source) == Some(source) {
            adjusted
        } else {
            store
                .apply_ocr_decision(
                    &adjusted,
                    OcrDecision::ChooseStock(fixture::IRON, source),
                    &now,
                )
                .unwrap()
        };
        let shown = super::comparison::confirm_stock(path, store, &selected, &now)
            .expect("confirmed stock");
        let added = store
            .split_ocr(&shown, 1, |page| files::read_ocr_panels(path, page), &now)
            .unwrap();
        let [first, second] = store.open_ocr_pair(id, added).unwrap();
        assert_eq!(first.observation_time(), earlier);
        assert_eq!(second.observation_time(), earlier);
        assert!(first.review.major_stocks.is_empty());
        assert_eq!(second.review.major_stocks, shown.review.major_stocks);
        let pair = store
            .preview_ocr_merge(&first, added)
            .expect("compare split drafts");
        let mut plan = OcrMergePlan::new(std::sync::Arc::new(pair));
        for n in 0..plan.pair().differences().len() {
            let report = if matches!(
                plan.pair().differences().get(n),
                Some(OcrDifference::Stock { .. })
            ) {
                added
            } else {
                id
            };
            assert!(plan.choose(n, report));
        }
        let read = |page: &_| files::read_ocr_panels(path, page);
        store
            .merge_ocr(&plan, read, &now)
            .expect("merge after splitting");
        let saved = store
            .open_ocr(id)
            .expect("read combined draft")
            .expect("stored");
        assert_eq!(saved.observation_time(), earlier);
        assert_eq!(saved.review.major_stocks, shown.review.major_stocks);
        assert_eq!(
            saved
                .choices
                .get(&fixture::IRON)
                .expect("working row")
                .stock,
            shown
                .choices
                .get(&fixture::IRON)
                .expect("original row")
                .stock
        );
        assert_eq!(saved.pages.len(), 2);
    })
}
