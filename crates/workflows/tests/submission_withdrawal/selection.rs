// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit partial correction after a completed withdrawal.

use super::{submit_partial, three_rows, withdraw_verified_row};
use std::path::Path;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reporting::api::model::ReportState;
use tallyline_reporting::api::{ReportHistoryRepository, ReportRepository};
use tallyline_shared_kernel::api::model::{CommodityId, RowId, Timestamp};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    ReceiptDecision, SubmissionCommand, SubmissionJob, SubmissionResolutionAction,
};
use tallyline_workflows::api::{ManualReleaseStore, ResolutionDraftStore};

fn resolved(path: &Path) -> (SqliteReferenceCache, SubmissionJob) {
    let (mut store, gate) = three_rows::gate(path).expect("three production rows");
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
    withdraw_verified_row(&mut store, decision.state());
    (store, decision.into_state())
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
    let unallocated = tallyline_shared_kernel::api::model::ReportId(901);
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
