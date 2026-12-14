// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit partial correction after a completed withdrawal.

use super::{submit_partial, three_rows, withdraw_verified_row};
use std::path::Path;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reporting::api::model::ReportState;
use tallyline_reporting::api::{ReportHistoryRepository, ReportRepository};
use tallyline_shared_kernel::api::model::{CommodityId, ReportId, RowId, Timestamp};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    ReceiptDecision, SubmissionCommand, SubmissionJob, SubmissionResolutionAction,
};
use tallyline_workflows::api::{ManualReleaseStore, ResolutionDraftStore};

fn resolved(path: &Path) -> (SqliteReferenceCache, SubmissionJob) {
    let (mut store, job) = resolved_partial(path, None);
    withdraw_verified_row(&mut store, &job);
    (store, job)
}

fn resolved_partial(
    path: &Path,
    placeholder: Option<CommodityId>,
) -> (SqliteReferenceCache, SubmissionJob) {
    let (mut store, gate) =
        three_rows::configured_gate(path, None, placeholder).expect("three production rows");
    let release = store.release_manual(&gate).expect("release the Report");
    let partial = submit_partial(&mut store, release.job());
    let decision = partial
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::RowDecision {
                row: RowId(2),
                decision: ReceiptDecision::NotReceived,
                at: Timestamp::from_seconds(1002),
            },
        ))
        .expect("record the middle row");
    store.save(&decision).expect("persist the statement");
    (store, decision.into_state())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11__report_copy_requires_ordered_entered_rows_without_confirmed_removals() {
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let (mut store, job) = resolved_partial(&root.path().join("subset.db"), Some(CommodityId(45)));
    withdraw_verified_row(&mut store, &job);
    let report = store
        .retained_report(job.request().header().report)
        .expect("read source")
        .expect("retained Report");
    let target = ReportId(901);
    let [removed, second, third, empty] = report.rows() else {
        panic!("expected three entered rows and one placeholder");
    };
    assert_eq!(report.withdrawn_rows(), &[removed.id()]);
    assert!(!empty.entered());
    for rows in [
        vec![removed.id(), third.id()],
        vec![second.id(), empty.id()],
        vec![third.id(), second.id()],
        vec![second.id(), second.id()],
        vec![RowId(404)],
        vec![],
    ] {
        assert!(
            report
                .duplicate_partial_rows_as_draft(target, &rows)
                .is_err(),
            "invalid selection {rows:?}"
        );
    }
    let copy = report
        .duplicate_partial_rows_as_draft(target, &[second.id(), third.id()])
        .expect("ordered, unaccepted production rows");
    assert_eq!(copy.rows().len(), 2);
    assert_eq!(copy.rows()[0].commodity(), second.commodity());
    assert_eq!(copy.rows()[1].commodity(), third.commodity());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11__copy_rechecks_values_independently_of_refreshed_deviations() {
    use tallyline_reporting::api::model::Deviation;

    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = root.path().join("reassessment.db");
    let (mut store, job) = self::resolved(&path);
    let id = job.request().header().report;
    let original = store.retained_report(id).unwrap().unwrap();
    assert_ne!(
        original.rows()[0].price_deviation(),
        Some(Deviation::NoReference)
    );
    drop(store);
    crate::refresh_deviation(&path).expect("refresh the comparison only");
    let mut store = SqliteReferenceCache::open(&path).expect("reopen after reassessment");
    let refreshed = store.retained_report(id).unwrap().unwrap();
    assert_eq!(
        refreshed.rows()[0].price_deviation(),
        Some(Deviation::NoReference)
    );
    assert_eq!(store.copy_attachment(job.id(), job.revision()), Ok(None));
    let copied = store
        .duplicate_selected(
            job.id(),
            job.revision(),
            vec![RowId(3)],
            Timestamp::from_seconds(1007),
            None,
        )
        .expect("copy after an unrelated reassessment");
    assert_eq!(copied.draft.rows()[0].price(), original.rows()[2].price());
    assert_eq!(store.retained_report(id).unwrap(), Some(refreshed));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11__changed_selected_price_blocks_the_offer_and_the_transaction() {
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = root.path().join("altered-row.db");
    let (mut store, job) = resolved_partial(&path, None);
    let at = Timestamp::from_seconds(1007);
    let selection = vec![RowId(3)];
    assert!(job.can_copy_selection(&selection));
    assert_eq!(store.copy_attachment(job.id(), job.revision()), Ok(None));
    let database = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        database
            .execute(
                "UPDATE reports SET payload=json_set(payload,'$.rows[2].price','123.47')",
                [],
            )
            .unwrap(),
        1,
    );
    drop(database);
    assert!(store.copy_attachment(job.id(), job.revision()).is_err());
    assert!(
        store
            .duplicate_selected(job.id(), job.revision(), selection, at, None)
            .is_err()
    );
    assert!(store.drafts().expect("after refusal").is_empty());
    assert_eq!(store.load(job.id()).unwrap(), Some(job));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_sub_11_r_nf_11__selected_copy_after_withdrawal_survives_restart() {
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = root.path().join("selection.db");
    let (mut store, job) = self::resolved(&path);
    let at = Timestamp::from_seconds(1007);
    let source = store
        .retained_report(job.request().header().report)
        .expect("read source")
        .expect("retained Report");
    assert_eq!(source.state(), ReportState::Withdrawn);
    assert!(
        store
            .duplicate_resolved(job.id(), job.revision(), at, None)
            .is_err()
    );
    assert!(
        store
            .duplicate_selected(job.id(), job.revision(), vec![RowId(1)], at, None)
            .is_err()
    );
    assert!(store.drafts().expect("after refusals").is_empty());
    let unallocated = ReportId(901);
    assert!(source.duplicate_as_draft(unallocated).is_err());
    for action in [
        SubmissionResolutionAction::RowsDuplicated {
            report: unallocated,
            rows: vec![RowId(2), RowId(3)],
            at,
        },
        SubmissionResolutionAction::SelectionDuplicated {
            report: unallocated,
            source_revision: job.revision(),
            rows: vec![RowId(3)],
            at,
        },
    ] {
        let fabricated = job
            .apply(SubmissionCommand::ResolveDelivery(action))
            .expect("well-formed selection");
        assert_eq!(
            store.save(&fabricated),
            Err(tallyline_submission::api::model::SubmissionRepositoryError::Invalid)
        );
    }
    let copied = store
        .duplicate_selected(job.id(), job.revision(), vec![RowId(3)], at, None)
        .expect("choose the third row alone");
    assert_eq!(copied.draft.state(), ReportState::Draft);
    assert_eq!(copied.draft.rows().len(), 1);
    assert_eq!(copied.draft.rows()[0].commodity(), CommodityId(44));
    assert_eq!(copied.draft.observed_at(), source.observed_at());
    assert_eq!(copied.draft.game_version(), source.game_version());
    assert_eq!(copied.origin.attempts(), job.attempts());
    assert!(matches!(
        copied.origin.resolution_actions().last(),
        Some(SubmissionResolutionAction::SelectionDuplicated { report, source_revision, rows, .. })
            if *report == copied.draft.id() && *source_revision == job.revision() && rows == &[RowId(3)]
    ));
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).expect("reopen after copying");
    assert_eq!(
        store.retained_report(source.id()).expect("read original"),
        Some(source.clone())
    );
    assert_eq!(
        store.load(job.id()).expect("read origin").as_ref(),
        Some(&copied.origin)
    );
    assert_eq!(
        store.drafts().expect("read new draft"),
        std::slice::from_ref(&copied.draft)
    );
    let mut edited = copied.draft;
    let version = edited.version();
    edited
        .add_commodity(CommodityId(43))
        .expect("add a commodity to the new Draft");
    store
        .save_draft(&edited, version)
        .expect("save new Draft values");
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).expect("reopen the edited Draft");
    assert_eq!(store.drafts().expect("read edited Draft"), [edited]);
    assert_eq!(
        store.load(job.id()).expect("immutable selection"),
        Some(copied.origin)
    );
    assert_eq!(
        store
            .retained_report(source.id())
            .expect("immutable source"),
        Some(source)
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_9_r_sub_11_r_nf_11__another_eligible_row_cannot_replace_the_selection_on_reopen() {
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = root.path().join("exchange.db");
    let (mut store, job) = self::resolved(&path);
    let at = Timestamp::from_seconds(1007);
    store
        .duplicate_selected(job.id(), job.revision(), vec![RowId(3)], at, None)
        .expect("copy the third row");
    drop(store);
    let db = rusqlite::Connection::open(&path).expect("open fixture");
    assert_eq!(
        db.execute(
            "UPDATE submission_jobs SET payload=replace(payload,?1,?2)
             WHERE instr(payload,?1)>0",
            [r#""rows":[3]"#, r#""rows":[2]"#],
        )
        .expect("exchange two individually eligible rows"),
        1
    );
    drop(db);
    assert!(matches!(
        SqliteReferenceCache::open(&path),
        Err(tallyline_adapter_storage::api::StorageError::InvalidCache)
    ));
}
