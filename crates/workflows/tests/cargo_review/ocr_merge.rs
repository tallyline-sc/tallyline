// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Revision checks, field choices and transactional ownership of merged drafts.

use super::super::captured_sheet;
use super::{At, admit, fixture, integrity};
use std::sync::Arc;
use tallyline_adapter_files::api::{self as files, PanelCopies};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::OcrMergePlan;
use tallyline_workflows::api::model::{
    OcrDecision, OcrDifference, OcrDraftError, PanelCopyFailure, ScrollCoverage,
};

fn partner(path: &std::path::Path, store: &mut SqliteReferenceCache) -> Result<ReportId, String> {
    let now = Timestamp::from_seconds(1_700);
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000))
        .map_err(|error| format!("panel store {error:?}"))?;
    for seed in [3, 4] {
        admit(store, path, seed, now).map_err(|error| format!("admit capture {error:?}"))?;
    }
    let id = fixture::IRON;
    let mut sheet =
        captured_sheet([3, 4], now).map_err(|error| format!("second sheet {error:?}"))?;
    let other_price = "2800"
        .parse()
        .map_err(|error| format!("partner price {error:?}"))?;
    assert!(sheet.correct_price(id, Some(other_price)));
    assert!(
        sheet.correct_stock(
            id,
            Some(
                "0".parse()
                    .map_err(|error| format!("zero stock {error:?}"))?
            )
        )
    );
    let evidence = sheet.draft_evidence().ok_or("partner evidence")?;
    let staged = evidence
        .stage(&mut copies)
        .map_err(|error| format!("stage partner {error:?}"))?;
    store
        .create_ocr(&staged, &copies, now)
        .map_err(|error| format!("save partner {error:?}"))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__joint_order_checks_both_revisions_and_preserves_corrections() -> Result<(), String> {
    integrity::with_stored(|path, store, first| {
        let now = Timestamp::from_seconds(1_700);
        let id = fixture::IRON;
        let other_price = "2800".parse().expect("unit price");
        let second = partner(path, store).expect("partner draft");
        let original = store.open_ocr(first).unwrap().unwrap();
        let price = "2700.5".parse().unwrap();
        let correction = OcrDecision::CorrectPrice(id, Some(price));
        let priced = store
            .apply_ocr_decision(&original, correction, &At(now))
            .unwrap();
        let zero = OcrDecision::CorrectStock(id, Some("0".parse().unwrap()));
        let shown = store.apply_ocr_decision(&priced, zero, &At(now)).unwrap();
        assert!(matches!(
            store.preview_ocr_merge(&original, second),
            Err(OcrDraftError::Conflict)
        ));
        assert!(matches!(
            store.preview_ocr_merge(&shown, first),
            Err(OcrDraftError::Grouping)
        ));
        let review = store.preview_ocr_merge(&shown, second).unwrap();
        assert_eq!(review.other(), second);
        assert_eq!(review.pages(), 4);
        assert_eq!(review.earliest(), fixture::NOW);
        assert_eq!(
            review.differences(),
            &[OcrDifference::Price {
                commodity: id,
                current: Some(price),
                other: Some(other_price)
            }]
        );
        let [checked, partner] = store.open_ocr_pair(first, second).unwrap();
        let order = review
            .page_order(&checked, &partner, |page| {
                files::read_ocr_panels(path, page)
            })
            .unwrap();
        assert_eq!(order.coverage(), &ScrollCoverage::Complete);
        assert_eq!(
            order
                .pages()
                .iter()
                .map(|page| page.capture())
                .collect::<Vec<_>>(),
            [2, 4, 1, 3].map(fixture::capture)
        );
        assert_eq!(
            order
                .pages()
                .iter()
                .map(|page| page.report())
                .collect::<Vec<_>>(),
            [first, second, first, second]
        );
        assert!(matches!(
            review.page_order(&shown, &partner, |_| Err(
                PanelCopyFailure::MissingOrChanged
            )),
            Err(OcrDraftError::Evidence(PanelCopyFailure::MissingOrChanged))
        ));
        let reopened = store.open_ocr(first).unwrap().unwrap();
        assert_eq!(reopened.review, shown.review);
        assert_eq!(reopened.choices, shown.choices);
        assert_eq!(store.ocr_drafts().unwrap(), [first, second]);

        let mut another = store.open_ocr(second).unwrap().unwrap();
        let equal = OcrDecision::CorrectPrice(id, Some(price));
        another = store.apply_ocr_decision(&another, equal, &At(now)).unwrap();
        let refreshed = store.preview_ocr_merge(&shown, second).unwrap();
        assert!(refreshed.differences().is_empty());
        assert_ne!(review, refreshed);
        assert!(matches!(
            review.page_order(&shown, &another, |_| Err(PanelCopyFailure::Unavailable)),
            Err(OcrDraftError::Conflict)
        ));
        assert_eq!(
            store.open_ocr(second).unwrap().unwrap().review,
            another.review
        );
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        db.execute(
            "UPDATE ocr_pages SET source_payload=source_payload||' ' WHERE report_id=?1",
            [i64::try_from(second.0).unwrap()],
        )
        .unwrap();
        assert!(matches!(
            store.preview_ocr_merge(&shown, second),
            Err(OcrDraftError::Invalid)
        ));
    })
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__merge_crosses_a_gap_only_after_every_difference_is_resolved() -> Result<(), String> {
    integrity::with_stored(|path, store, first| {
        let second = partner(path, store).expect("partner draft");
        let at = At(Timestamp::from_seconds(1800));
        let id = fixture::IRON;
        let original = store.open_ocr(first).expect("read").expect("draft");
        let corrected = store
            .apply_ocr_decision(
                &original,
                OcrDecision::CorrectPrice(id, Some("2600".parse().expect("price"))),
                &at,
            )
            .expect("correct price");
        let shown = store
            .apply_ocr_decision(
                &corrected,
                OcrDecision::CorrectStock(id, Some("17".parse().expect("stock"))),
                &at,
            )
            .expect("correct stock");
        let pair = store.preview_ocr_merge(&shown, second).expect("compare");
        let mut plan = OcrMergePlan::new(Arc::new(pair));
        let read = |page: &_| files::read_ocr_panels(path, page);
        assert!(!plan.choose(0, ReportId(700)));
        assert!(!plan.choose(2, first));
        assert!(plan.choose(0, second));
        assert!(!plan.resolved());
        assert!(matches!(
            store.merge_ocr(&plan, read, &at),
            Err(OcrDraftError::Invalid)
        ));
        assert!(plan.choose(1, first));
        assert!(plan.resolved());
        assert_eq!(plan.selected(0), Some(second));
        assert!(matches!(
            store.merge_ocr(&plan, read, &At(Timestamp::from_seconds(87401))),
            Err(OcrDraftError::Invalid)
        ));
        assert!(matches!(
            store.merge_ocr(&plan, |_| Err(PanelCopyFailure::MissingOrChanged), &at),
            Err(OcrDraftError::Evidence(_))
        ));
        let other = store.open_ocr(second).expect("partner").expect("draft");
        store.merge_ocr(&plan, read, &at).expect("confirmed merge");
        let mut reopened = SqliteReferenceCache::open(path.join("test.db")).expect("restart");
        assert_eq!(reopened.ocr_drafts().expect("list"), [first]);
        assert!(
            reopened
                .open_ocr(second)
                .expect("check old identity")
                .is_none()
        );
        let saved = reopened
            .open_ocr(first)
            .expect("read")
            .expect("merged draft");
        assert_eq!(saved.observation_time(), fixture::NOW);
        assert_eq!(saved.review.age, None);
        assert_eq!(saved.findings.scroll, ScrollCoverage::Complete);
        assert!(!saved.findings.full_coverage);
        let row = saved.choices.get(&id).expect("iron");
        assert_eq!(row.price, other.choices.get(&id).expect("other").price);
        assert_eq!(row.stock, shown.choices.get(&id).expect("shown").stock);
        let order = [2, 4, 1, 3].map(fixture::capture);
        assert_eq!(
            row.sources.iter().map(|s| s.capture).collect::<Vec<_>>(),
            order
        );
        assert_eq!(
            saved
                .pages
                .iter()
                .map(|p| p.image.origin().id)
                .collect::<Vec<_>>(),
            order
        );
        for page in &saved.pages {
            let from = shown
                .pages
                .iter()
                .chain(&other.pages)
                .find(|p| p.image.origin().id == page.image.origin().id)
                .expect("source");
            assert_eq!(page.digest, from.digest);
            assert_eq!(page.cards, from.cards);
            assert_eq!(read(page).expect("pair"), read(from).expect("source"));
        }
        assert!(matches!(
            reopened.merge_ocr(&plan, read, &at),
            Err(OcrDraftError::Conflict)
        ));
    })
}

#[test]
fn a_failed_final_write_or_a_late_edit_preserves_both_drafts() -> Result<(), String> {
    integrity::with_stored(|path, store, first| {
        let second = partner(path, store).expect("partner draft");
        let at = At(Timestamp::from_seconds(1800));
        let [shown, other] = store.open_ocr_pair(first, second).expect("drafts");
        let pair = store.preview_ocr_merge(&shown, second).expect("comparison");
        let mut plan = OcrMergePlan::new(Arc::new(pair));
        for n in 0..plan.pair().differences().len() {
            assert!(plan.choose(n, first));
        }
        let db = rusqlite::Connection::open(path.join("test.db")).expect("test database");
        db.execute_batch("CREATE TRIGGER reject_merge BEFORE DELETE ON reports BEGIN SELECT RAISE(ABORT,'stop'); END;").expect("trigger");
        let read = |page: &_| files::read_ocr_panels(path, page);
        assert!(matches!(
            store.merge_ocr(&plan, read, &at),
            Err(OcrDraftError::Unavailable)
        ));
        let [left, right] = store.open_ocr_pair(first, second).expect("rollback");
        assert_eq!(left.review, shown.review);
        assert_eq!(right.review, other.review);
        db.execute_batch("DROP TRIGGER reject_merge")
            .expect("end fault");
        let mut writer = Some(SqliteReferenceCache::open(path.join("test.db")).expect("writer"));
        let result = store.merge_ocr(
            &plan,
            |page| {
                if let Some(mut writer) = writer.take() {
                    writer
                        .apply_ocr_decision(
                            &other,
                            OcrDecision::CorrectPrice(fixture::IRON, None),
                            &at,
                        )
                        .expect("concurrent edit");
                }
                read(page)
            },
            &at,
        );
        assert!(writer.is_none());
        assert!(matches!(result, Err(OcrDraftError::Conflict)));
        let [left, right] = store.open_ocr_pair(first, second).expect("both present");
        assert_eq!(left.review, shown.review);
        assert_ne!(right.review, other.review);
    })
}
