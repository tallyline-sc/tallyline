// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A later exact receipt can expand the accepted set after withdrawal.

use super::{submit_partial, three_rows, withdraw_verified_row};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reference_data::api::model::{LocalPriorProjection, LocalPriorRevocation};
use tallyline_reporting::api::ReportHistoryRepository;
use tallyline_reporting::api::model::ReportState;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    ReceiptDecision, SubmissionCommand, SubmissionResolutionAction, SubmissionRowResult,
    VerifiedUexReport,
};
use tallyline_workflows::api::{
    EventOutbox, ManualReleaseStore, OutboxKind, SubmissionWithdrawalStore,
};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_val_7_q_manual_r_nf_11__late_receipt_preserves_the_earlier_row_withdrawal() {
    let directory =
        tempfile::tempdir_in(std::env::temp_dir()).expect("isolated database directory");
    let path = directory.path().join("late-verified.db");
    let (mut store, gate) = three_rows::gate(&path).expect("three production rows");
    let release = store.release_manual(&gate).expect("release the Report");
    let partial = submit_partial(&mut store, release.job());
    let report_id = partial.request().header().report;
    let first = &partial.request().rows()[0];
    let middle = &partial.request().rows()[1];
    let decision = partial
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::RowDecision {
                row: middle.id(),
                decision: ReceiptDecision::NotReceived,
                at: Timestamp::from_seconds(1002),
            },
        ))
        .expect("record the user's statement for the middle row");
    store.save(&decision).expect("persist the statement");
    withdraw_verified_row(&mut store, decision.state());
    drop(store);

    let mut store = SqliteReferenceCache::open(&path).expect("reopen after withdrawal");
    let before = store
        .retained_report(report_id)
        .expect("read Report")
        .expect("retained Report");
    assert_eq!(before.state(), ReportState::Withdrawn);
    assert_eq!(before.withdrawn_rows(), &[first.id()]);
    let origin = store
        .load(partial.id())
        .expect("load the origin")
        .expect("retained submission");
    assert_eq!(&origin, decision.state());
    assert_eq!(
        origin.row_result(middle.id()),
        Some(SubmissionRowResult::NotReceivedByUser)
    );
    assert!(origin.can_check_receipts());
    let attempted = origin
        .attempts()
        .last()
        .expect("original attempt")
        .date_added();
    let proof = VerifiedUexReport::from_lookup_at(
        731,
        origin.request().header().terminal,
        middle.commodity(),
        attempted,
        origin.request(),
        attempted,
    )
    .expect("match a distinct receipt to the middle row");
    let late = origin
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::Verified {
                receipts: vec![proof],
                at: Timestamp::from_seconds(1007),
            },
        ))
        .expect("admit later positive evidence for the same attempt");
    store
        .save(&late)
        .expect("commit the new receipt and the revised accepted set");
    store
        .save(&late)
        .expect("repeat the same save idempotently");
    drop(store);

    let mut store = SqliteReferenceCache::open(&path).expect("reopen after verification");
    let report = store
        .retained_report(report_id)
        .expect("read Report")
        .expect("retained Report");
    assert_eq!(report.state(), ReportState::PartiallyAccepted);
    assert_eq!(report.withdrawn_rows(), &[first.id()]);
    assert_eq!(report.rows(), before.rows());
    assert_eq!(report.release_binding(), before.release_binding());
    let saved = store
        .load(origin.id())
        .expect("load the origin")
        .expect("retained submission");
    assert_eq!(&saved, late.state());
    assert_eq!(saved.attempts(), partial.attempts());
    assert!(
        saved
            .resolution_actions()
            .starts_with(origin.resolution_actions())
    );
    assert!(matches!(
        saved.row_result(middle.id()),
        Some(SubmissionRowResult::Accepted(_))
    ));
    assert!(saved.retry().is_err());

    let history = store.accepted_history().expect("load accepted priors");
    assert_eq!(history.records().len(), 2);
    for (row, projection) in [
        (
            first,
            LocalPriorProjection::Revoked(LocalPriorRevocation::Withdrawn),
        ),
        (middle, LocalPriorProjection::Active),
    ] {
        let record = history
            .records()
            .iter()
            .find(|record| record.prior().commodity() == row.commodity())
            .expect("retain the exact accepted row");
        assert_eq!(record.projection(), projection);
    }
    let clearances = store
        .withdrawal_clearances()
        .expect("load cooldown clearances");
    assert_eq!(clearances.len(), 1);
    let now = Timestamp::from_seconds(1008);
    assert!(clearances[0].clears(&saved, first.id(), now));
    assert!(!clearances[0].clears(&saved, middle.id(), now));
    let events = store.pending_events().expect("read committed events");
    let mut withdrawn = events
        .iter()
        .filter(|event| event.kind() == OutboxKind::ReportWithdrawn);
    let original = withdrawn
        .next()
        .expect("retain the original withdrawal event");
    assert_eq!(original.id().aggregate_id(), report_id.0);
    assert_eq!(original.id().version(), before.version());
    assert!(withdrawn.next().is_none());
}
