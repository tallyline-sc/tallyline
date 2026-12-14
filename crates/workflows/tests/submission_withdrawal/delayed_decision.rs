// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A final non-receipt decision can complete an earlier row withdrawal.

#[path = "late_verified.rs"]
mod late_verified;
#[path = "selection.rs"]
mod selection;

use super::{Clock, three_rows};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    LifecycleRefresh, PayloadHash, ReceiptDecision, RowEditability, RowFailureKind,
    RowFailureSource, SubmissionCommand, SubmissionJob, SubmissionResolutionAction,
    SubmissionResult, UexErrorCode, UexLifecycleObservation, UexReportStatus, VerifiedUexReport,
    WithdrawalResponse, WithdrawalSelection,
};

fn submit_partial(store: &mut SqliteReferenceCache, job: &SubmissionJob) -> SubmissionJob {
    let date_added = job.request().header().observed_at;
    let sending = job
        .apply(SubmissionCommand::Begin {
            at: Timestamp::from_seconds(1000),
            payload_hash: PayloadHash::new([8; 32]),
            date_added,
        })
        .expect("begin the released submission");
    store.save(&sending).expect("persist the attempt");
    let request = sending.state().request();
    let receipt = VerifiedUexReport::from_lookup_at(
        730,
        request.header().terminal,
        request.rows()[0].commodity(),
        date_added,
        request,
        date_added,
    )
    .expect("verify the first row against the attempted observation");
    let partial = sending
        .state()
        .apply(SubmissionCommand::Complete {
            at: Timestamp::from_seconds(1001),
            result: SubmissionResult::PartialError {
                code: UexErrorCode::classified(
                    "invalid_status_buy".to_owned(),
                    RowFailureKind::InvalidBuyStatus,
                )
                .expect("classify the third-row refusal"),
                row: Some(2),
                source: RowFailureSource::Index,
                receipts: vec![receipt],
            },
        })
        .expect("leave the middle row unresolved");
    store.save(&partial).expect("persist the partial result");
    partial.into_state()
}

fn withdraw_verified_row(store: &mut SqliteReferenceCache, job: &SubmissionJob) {
    use tallyline_workflows::api::{SubmissionLifecycleStore, SubmissionWithdrawalStore};

    let receipt = job
        .verified_row_receipts()
        .next()
        .expect("verified first row");
    let read = store
        .claim_lifecycle_read(job, LifecycleRefresh::Manual, Timestamp::from_seconds(1002))
        .expect("admit a lifecycle read")
        .expect("the verified row is eligible");
    let editable = UexLifecycleObservation::new(
        receipt.clone(),
        UexReportStatus::Pending,
        RowEditability::Editable,
        Timestamp::from_seconds(1003),
    );
    let lifecycle = store
        .commit_lifecycle_read(&read, &[editable])
        .expect("record editability");
    let claim = store
        .claim_withdrawal(
            job,
            WithdrawalSelection {
                row: receipt.row(),
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .expect("claim the first row");
    let removed =
        WithdrawalResponse::try_removed(claim, receipt.id(), Timestamp::from_seconds(1005))
            .expect("match the removal to its claim")
            .complete(&Clock(Timestamp::from_seconds(1006)));
    store
        .commit_withdrawal(&removed)
        .expect("persist the removal");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_val_7_q_manual_r_nf_11__last_decision_completes_withdrawal_once() {
    use tallyline_reference_data::api::AcceptedPriorHistoryStore;
    use tallyline_reference_data::api::model::{LocalPriorProjection, LocalPriorRevocation};
    use tallyline_reporting::api::ReportHistoryRepository;
    use tallyline_reporting::api::model::ReportState;
    use tallyline_workflows::api::{EventOutbox, ManualReleaseStore, OutboxKind};

    let directory = tempfile::tempdir_in(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")))
        .expect("isolated database directory");
    let path = directory.path().join("delayed-decision.db");
    let (mut store, gate) = three_rows::gate(&path).expect("three production rows");
    let release = store.release_manual(&gate).expect("release the Report");
    let job = submit_partial(&mut store, release.job());
    let report_id = job.request().header().report;
    let first = &job.request().rows()[0];
    let middle = job.request().rows()[1].id();
    withdraw_verified_row(&mut store, &job);
    drop(store);

    let mut store = SqliteReferenceCache::open(&path).expect("reopen after withdrawal");
    let before = store
        .retained_report(report_id)
        .expect("read Report")
        .expect("retained Report");
    assert_eq!(before.state(), ReportState::PartiallyAccepted);
    assert_eq!(before.withdrawn_rows(), &[first.id()]);
    let events = store.pending_events().expect("read pending events");
    assert!(
        !events
            .iter()
            .any(|event| event.kind() == OutboxKind::ReportWithdrawn),
        "the unresolved middle row prevents whole-Report withdrawal"
    );
    let saved = store
        .load(job.id())
        .expect("read origin")
        .expect("retained origin");
    assert_eq!(
        saved, job,
        "withdrawal must preserve the partial submission"
    );
    assert!(saved.can_decide_row(middle));
    let decision = saved
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::RowDecision {
                row: middle,
                decision: ReceiptDecision::NotReceived,
                at: Timestamp::from_seconds(1007),
            },
        ))
        .expect("resolve the last outstanding row");
    store.save(&decision).expect("commit the decision");
    store
        .save(&decision)
        .expect("repeat the same save idempotently");
    drop(store);

    let mut store = SqliteReferenceCache::open(&path).expect("reopen after the last decision");
    let report = store
        .retained_report(report_id)
        .expect("read Report")
        .expect("retained Report");
    assert_eq!(
        report.state(),
        ReportState::Withdrawn,
        "the only accepted row was withdrawn before the final non-receipt decision"
    );
    assert_eq!(report.withdrawn_rows(), &[first.id()]);
    let history = store.accepted_history().expect("read accepted priors");
    assert_eq!(history.records().len(), 1);
    let prior = &history.records()[0];
    assert_eq!(prior.prior().commodity(), first.commodity());
    assert_eq!(
        prior.projection(),
        LocalPriorProjection::Revoked(LocalPriorRevocation::Withdrawn)
    );
    let events = store.pending_events().expect("read committed events");
    assert_eq!(
        events
            .iter()
            .filter(|event| event.kind() == OutboxKind::RowWithdrawalChanged)
            .count(),
        1
    );
    let mut completed = events
        .iter()
        .filter(|event| event.kind() == OutboxKind::ReportWithdrawn);
    let event = completed.next().expect("publish whole-Report withdrawal");
    assert_eq!(event.id().aggregate_id(), report_id.0);
    assert_eq!(event.id().version(), report.version());
    assert!(
        completed.next().is_none(),
        "saving the decision twice must publish only once"
    );
}
