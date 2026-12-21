// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit grouping of nearby terminal reports.

use tallyline_adapter_files::api::PanelCopies;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::OcrDraftError;

use super::super::captured_sheet;
use super::{admit, fixture, integrity};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__separate_creation_needs_the_current_drafts_on_both_sides_of_the_window()
-> Result<(), String> {
    integrity::with_stored(|path, store, first| {
        let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
        let middle = Timestamp::from_seconds(1_600);
        let last = Timestamp::from_seconds(2_200);
        for seed in [3, 4] {
            admit(store, path, seed, middle).unwrap();
        }
        let mut sheet = captured_sheet([3, 4], middle).unwrap();
        assert!(sheet.correct_price(fixture::IRON, Some("2700.5".parse().unwrap())));
        let incoming = sheet.draft_evidence().unwrap();
        let staged = incoming.stage(&mut copies).unwrap();
        let one = store.ocr_grouping(&staged).unwrap().unwrap();
        assert_eq!(one.reports().collect::<Vec<_>>(), [first]);

        for seed in [5, 6] {
            admit(store, path, seed, last).unwrap();
        }
        let later = captured_sheet([5, 6], last)
            .unwrap()
            .draft_evidence()
            .unwrap();
        let late = later.stage(&mut copies).unwrap();
        assert!(store.ocr_grouping(&late).unwrap().is_none());
        let second = store.create_ocr(&late, &copies, last).unwrap();
        assert_eq!(
            store.create_separate_ocr(&staged, &copies, last, &one),
            Err(OcrDraftError::Grouping)
        );
        assert_eq!(store.ocr_drafts().unwrap(), [second, first]);

        let both = store.ocr_grouping(&staged).unwrap().unwrap();
        assert_eq!(both.reports().collect::<Vec<_>>(), [first, second]);
        assert_eq!(
            store.create_ocr(&staged, &copies, last),
            Err(OcrDraftError::Grouping)
        );
        let other = captured_sheet([3, 4], middle)
            .unwrap()
            .draft_evidence()
            .unwrap();
        let changed = other.stage(&mut copies).unwrap();
        assert_eq!(
            store.create_separate_ocr(&changed, &copies, last, &both),
            Err(OcrDraftError::Grouping)
        );
        let mut queued = Vec::new();
        store
            .restore_captures(|source| {
                queued.push(source.origin().id);
                Ok(())
            })
            .unwrap();
        assert_eq!(queued, [3, 4].map(fixture::capture));
        let third = store
            .create_separate_ocr(&staged, &copies, last, &both)
            .unwrap();
        assert_eq!(
            store.create_separate_ocr(&staged, &copies, last, &both),
            Err(OcrDraftError::Conflict)
        );
        let mut reopened = SqliteReferenceCache::open(path.join("test.db")).unwrap();
        assert_eq!(reopened.ocr_drafts().unwrap(), [third, second, first]);
        for (report, seeds) in [(first, [2, 1]), (second, [6, 5]), (third, [4, 3])] {
            let opened = reopened.open_ocr(report).unwrap().unwrap();
            let ids: Vec<_> = opened
                .pages
                .iter()
                .map(|page| page.image.origin().id)
                .collect();
            assert_eq!(ids, seeds.map(fixture::capture));
            if report == third {
                let choice = opened.choices[&fixture::IRON].price.unwrap();
                assert_eq!(choice.value, "2700.5".parse().unwrap());
                assert_eq!(choice.source, None);
            }
        }
        reopened
            .restore_captures(|_| panic!("already saved"))
            .unwrap();
    })
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__join_keeps_reviewed_values_and_transfers_only_the_confirmed_queue_pages()
-> Result<(), String> {
    use super::At;
    use tallyline_adapter_files::api as files;
    use tallyline_workflows::api::model::{OcrDecision, OcrSide, PanelCopyFailure};

    integrity::with_stored(|path, store, id| {
        let now = Timestamp::from_seconds(1_600);
        let at = At(now);
        let mut copies =
            PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).expect("copies");
        for seed in [3, 4] {
            admit(store, path, seed, now).expect("queue");
        }
        let iron = fixture::IRON;
        let shown = store.open_ocr(id).expect("read").expect("draft");
        let zero = OcrDecision::CorrectStock(iron, Some("0".parse().expect("stock")));
        let edited = store
            .apply_ocr_decision(&shown, zero, &at)
            .expect("stock correction");
        let edited = super::comparison::confirm_stock(path, store, &edited, &at)
            .expect("confirmed zero stock");
        assert!(edited.review.major_stocks.contains_key(&iron));
        let mut sheet = captured_sheet([3, 4], now).expect("sheet");
        let price = "2700.5".parse().expect("price");
        assert!(sheet.correct_price(iron, Some(price)));
        assert!(sheet.correct_stock(iron, Some("17".parse().expect("stock"))));
        let incoming = sheet.draft_evidence().expect("incoming pages");
        let staged = incoming.stage(&mut copies).expect("stage");
        let grouping = store.ocr_grouping(&staged).expect("match").expect("nearby");
        let mut plan = store
            .preview_ocr_join(&staged, &grouping, id)
            .expect("compare");
        assert_eq!(plan.pair().pages(), 4);
        assert_eq!(plan.pair().differences().len(), 2);
        let read = |page: &_| files::read_ocr_panels(path, page);
        assert!(plan.select(0, OcrSide::Other));
        assert_eq!(
            store.join_ocr(&staged, &grouping, &plan, read, &at),
            Err(OcrDraftError::Invalid)
        );
        assert!(plan.select(1, OcrSide::Current));
        assert_eq!(
            store.join_ocr(
                &staged,
                &grouping,
                &plan,
                |_| Err(PanelCopyFailure::MissingOrChanged),
                &at
            ),
            Err(OcrDraftError::Evidence(PanelCopyFailure::MissingOrChanged))
        );
        assert_eq!(
            store.join_ocr(
                &staged,
                &grouping,
                &plan,
                read,
                &At(Timestamp::from_seconds(87_401))
            ),
            Err(OcrDraftError::Invalid)
        );
        let db = rusqlite::Connection::open(path.join("test.db")).expect("database");
        db.execute_batch("CREATE TRIGGER reject_join AFTER DELETE ON capture_queue WHEN (SELECT count(*) FROM capture_queue)=0 BEGIN SELECT RAISE(ABORT,'stop'); END;").expect("inject failure");
        assert_eq!(
            store.join_ocr(&staged, &grouping, &plan, read, &at),
            Err(OcrDraftError::Unavailable)
        );
        db.execute_batch("DROP TRIGGER reject_join")
            .expect("remove trigger");
        let mut queued = Vec::new();
        store
            .restore_captures(|image| {
                queued.push(image.origin().id);
                Ok(())
            })
            .expect("rollback");
        assert_eq!(queued, [3, 4].map(fixture::capture));
        assert_eq!(
            store.open_ocr(id).expect("read").expect("original").review,
            edited.review
        );
        store
            .join_ocr(&staged, &grouping, &plan, read, &at)
            .expect("join");
        let mut reopened = SqliteReferenceCache::open(path.join("test.db")).expect("restart");
        assert_eq!(reopened.ocr_drafts().expect("reports"), [id]);
        reopened
            .restore_captures(|_| panic!("already assigned"))
            .expect("queue");
        let saved = reopened.open_ocr(id).expect("read").expect("joined draft");
        assert_eq!(saved.observation_time(), fixture::NOW);
        assert_eq!(saved.created_at, shown.created_at);
        assert_eq!(saved.review.revision, edited.review.revision + 1);
        assert_eq!(
            saved
                .pages
                .iter()
                .map(|p| p.image.origin().id)
                .collect::<Vec<_>>(),
            [2, 4, 1, 3].map(fixture::capture)
        );
        for page in &saved.pages {
            read(page).expect("retained masked panels");
        }
        let row = saved.choices.get(&iron).expect("iron");
        assert_eq!(row.stock, edited.choices[&iron].stock);
        assert_eq!(saved.review.major_stocks, edited.review.major_stocks);
        assert_eq!(row.price.expect("chosen price").value, price);
        assert_eq!(row.sources.len(), 4);
        assert_eq!(
            reopened.join_ocr(&staged, &grouping, &plan, read, &at),
            Err(OcrDraftError::Conflict)
        );
    })
}

#[test]
fn a_change_to_another_matching_draft_cancels_the_queue_transfer() -> Result<(), String> {
    use super::At;
    use tallyline_adapter_files::api as files;
    use tallyline_workflows::api::model::{OcrDecision, OcrSide};

    integrity::with_stored(|path, store, first| {
        let now = At(Timestamp::from_seconds(2200));
        let mut copies =
            PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).expect("copies");
        let later = captured_sheet([5, 6], now.0)
            .expect("later")
            .draft_evidence()
            .expect("pages");
        let staged = later.stage(&mut copies).expect("stage later");
        for seed in [5, 6] {
            admit(store, path, seed, now.0).expect("later images");
        }
        let second = store
            .create_ocr(&staged, &copies, now.0)
            .expect("separate report");
        let at = Timestamp::from_seconds(1600);
        for seed in [3, 4] {
            admit(store, path, seed, at).expect("middle images");
        }
        let middle = captured_sheet([3, 4], at)
            .expect("middle")
            .draft_evidence()
            .expect("pages");
        let staged = middle.stage(&mut copies).expect("stage middle");
        let decision = store
            .ocr_grouping(&staged)
            .expect("group")
            .expect("matches");
        assert_eq!(decision.reports().collect::<Vec<_>>(), [first, second]);
        let mut plan = store
            .preview_ocr_join(&staged, &decision, second)
            .expect("comparison");
        for index in 0..plan.pair().differences().len() {
            assert!(plan.select(index, OcrSide::Current));
        }
        let [before, target] = store.open_ocr_pair(first, second).expect("originals");
        let mut writer = Some(SqliteReferenceCache::open(path.join("test.db")).expect("writer"));
        let result = store.join_ocr(
            &staged,
            &decision,
            &plan,
            |page| {
                if let Some(mut writer) = writer.take() {
                    writer
                        .apply_ocr_decision(
                            &before,
                            OcrDecision::CorrectPrice(
                                fixture::IRON,
                                Some("8100".parse().expect("price")),
                            ),
                            &now,
                        )
                        .expect("edit another draft");
                }
                files::read_ocr_panels(path, page)
            },
            &now,
        );
        assert!(writer.is_none());
        assert_eq!(result, Err(OcrDraftError::Grouping));
        let [changed, untouched] = store.open_ocr_pair(first, second).expect("both drafts");
        assert_ne!(before.review, changed.review);
        assert_eq!(target.review, untouched.review);
        let fresh = store
            .ocr_grouping(&staged)
            .expect("refresh")
            .expect("still queued");
        let plan = store
            .preview_ocr_join(&staged, &fresh, second)
            .expect("fresh comparison");
        assert!(plan.resolved());
        store
            .join_ocr(
                &staged,
                &fresh,
                &plan,
                |page| files::read_ocr_panels(path, page),
                &now,
            )
            .expect("fresh decision");
        let [retained, joined] = store
            .open_ocr_pair(first, second)
            .expect("distinct reports");
        assert_eq!(retained.review, changed.review);
        assert_eq!(joined.pages.len(), 4);
        assert_eq!(joined.observation_time(), at);
    })
}
