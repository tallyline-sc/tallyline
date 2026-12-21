// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit row withdrawal through public workflows and real SQLite persistence.

#![cfg(test)]

#[path = "submission_withdrawal/cooldown.rs"]
mod cooldown;
#[path = "submission_withdrawal/delayed_decision.rs"]
mod delayed_decision;
#[path = "submission_withdrawal/guards.rs"]
mod guards;
#[path = "submission_withdrawal/service_holds.rs"]
mod service_holds;
mod support;
#[path = "manual_release/three_rows.rs"]
mod three_rows;
#[path = "support/withdrawal_origin.rs"]
mod withdrawal_origin;

use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reporting::api::ReportHistoryRepository;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    WithdrawalFailure, WithdrawalOutcome, WithdrawalResponse, WithdrawalSelection,
};
use tallyline_workflows::api::SubmissionWithdrawalStore;

struct Clock(Timestamp);
impl tallyline_shared_kernel::api::Clock for Clock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

fn refresh_deviation(path: &std::path::Path) -> rusqlite::Result<()> {
    let database = rusqlite::Connection::open(path)?;
    assert_eq!(
        database.execute(
            "UPDATE reports SET version=version+1, payload=json_set(payload,'$.rows[0].price_decision.deviation','no-reference')",
            [],
        )?,
        1,
    );
    Ok(())
}

fn withdraw(origin: &mut withdrawal_origin::Origin, index: usize, at: Timestamp) {
    let receipt = &origin.receipts[index];
    let withdrawal_revision = origin
        .store
        .load_withdrawal(origin.job.id())
        .expect("read the previous removal")
        .map(|ledger| ledger.revision());
    let claim = origin
        .store
        .claim_withdrawal(
            &origin.job,
            WithdrawalSelection {
                row: receipt.row(),
                lifecycle_revision: origin.lifecycle.revision(),
                withdrawal_revision,
            },
            at,
        )
        .expect("claim the selected row");
    let removed = WithdrawalResponse::try_removed(claim, receipt.id(), at)
        .expect("match the removal to its receipt")
        .complete(&Clock(at));
    origin
        .store
        .commit_withdrawal(&removed)
        .expect("commit the removal");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_val_7_q_manual_r_nf_11__consolidated_result_never_clears_or_retries_the_row() {
    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let path = directory.path().join("consolidated.db");
    let withdrawal_origin::Origin {
        mut store,
        job,
        report,
        lifecycle,
        ..
    } = withdrawal_origin::accepted(&path);
    let priors = store.accepted_history().unwrap();
    let row = job.request().rows()[0].id();
    let claim = store
        .claim_withdrawal(
            &job,
            WithdrawalSelection {
                row,
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .unwrap();
    let completed = WithdrawalResponse::failed(claim, WithdrawalFailure::Consolidated)
        .complete(&Clock(Timestamp::from_seconds(1005)));
    let committed = store.commit_withdrawal(&completed).unwrap();
    assert_eq!(
        committed.outcome(row),
        Some(&WithdrawalOutcome::Failed(WithdrawalFailure::Consolidated))
    );
    assert!(store.withdrawal_clearances().unwrap().is_empty());
    assert_eq!(store.accepted_history().unwrap(), priors);
    assert_eq!(store.retained_report(report.id()).unwrap(), Some(report));
    assert!(
        store
            .claim_withdrawal(
                &job,
                WithdrawalSelection {
                    row,
                    lifecycle_revision: lifecycle.revision(),
                    withdrawal_revision: Some(committed.revision())
                },
                Timestamp::from_seconds(1006)
            )
            .is_err()
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_val_7_q_manual_r_nf_11__both_prior_race_orders_retain_the_first_reason_and_both_positive_facts()
 {
    use tallyline_reference_data::api::model::{LocalPriorProjection, LocalPriorRevocation};
    use tallyline_submission::api::model::{
        LifecycleRefresh, RowEditability, UexLifecycleObservation, UexReportStatus,
    };
    use tallyline_workflows::api::{EventOutbox, OutboxKind, SubmissionLifecycleStore};
    enum Order {
        PriorFirst,
        RemovalFirst,
    }
    for order in [Order::PriorFirst, Order::RemovalFirst] {
        let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
        let withdrawal_origin::Origin {
            mut store,
            job,
            report,
            lifecycle,
            receipts,
        } = withdrawal_origin::accepted(&directory.path().join("race.db"));
        let before = store.accepted_history().unwrap();
        let row = receipts[0].row();
        let claim = store
            .claim_withdrawal(
                &job,
                WithdrawalSelection {
                    row,
                    lifecycle_revision: lifecycle.revision(),
                    withdrawal_revision: None,
                },
                Timestamp::from_seconds(1004),
            )
            .unwrap();
        let read = store
            .claim_lifecycle_read(
                &job,
                LifecycleRefresh::Manual,
                Timestamp::from_seconds(1062),
            )
            .unwrap()
            .unwrap();
        let declined = UexLifecycleObservation::new(
            receipts[0].clone(),
            UexReportStatus::Declined,
            RowEditability::NotEditable,
            Timestamp::from_seconds(1063),
        );
        let removed =
            WithdrawalResponse::try_removed(claim, receipts[0].id(), Timestamp::from_seconds(1064))
                .unwrap()
                .complete(&Clock(Timestamp::from_seconds(1065)));
        let expected = match order {
            Order::PriorFirst => {
                store
                    .commit_lifecycle_read(&read, std::slice::from_ref(&declined))
                    .unwrap();
                store.commit_withdrawal(&removed).unwrap();
                LocalPriorRevocation::Declined
            }
            Order::RemovalFirst => {
                store.commit_withdrawal(&removed).unwrap();
                store
                    .commit_lifecycle_read(&read, std::slice::from_ref(&declined))
                    .unwrap();
                LocalPriorRevocation::Withdrawn
            }
        };
        let ledger = store.load_withdrawal(job.id()).unwrap().unwrap();
        assert_eq!(
            ledger.outcome(row),
            Some(&WithdrawalOutcome::Succeeded(Timestamp::from_seconds(1064)))
        );
        assert_eq!(
            store
                .load_lifecycle(job.id())
                .unwrap()
                .unwrap()
                .observation(row),
            Some(&declined)
        );
        let priors = store.accepted_history().unwrap();
        assert_eq!(
            priors.records()[0].projection(),
            LocalPriorProjection::Revoked(expected)
        );
        assert_eq!(&priors.records()[1..], &before.records()[1..]);
        assert_eq!(
            store
                .retained_report(report.id())
                .unwrap()
                .unwrap()
                .withdrawn_rows(),
            &[row]
        );
        assert_eq!(store.withdrawal_clearances().unwrap().len(), 1);
        assert_eq!(store.commit_withdrawal(&removed).unwrap(), ledger);
        store.commit_lifecycle_read(&read, &[declined]).unwrap();
        assert_eq!(
            store
                .pending_events()
                .unwrap()
                .iter()
                .filter(|event| event.kind() == OutboxKind::RowWithdrawalChanged)
                .count(),
            1
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__interrupted_claim_recovers_once_as_uncertain_without_clearance() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_submission::api::SubmissionJobRepository;
    use tallyline_workflows::api::{EventOutbox, OutboxKind};
    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let path = directory.path().join("interrupted.db");
    let withdrawal_origin::Origin {
        mut store,
        job,
        report,
        lifecycle,
        ..
    } = withdrawal_origin::accepted(&path);
    let row = job.request().rows()[0].id();
    let priors = store.accepted_history().unwrap();
    store
        .claim_withdrawal(
            &job,
            WithdrawalSelection {
                row,
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .unwrap();
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).unwrap();
    store
        .recover_withdrawals(Timestamp::from_seconds(1005))
        .unwrap();
    let recovered = store.load_withdrawal(job.id()).unwrap().unwrap();
    assert_eq!(
        recovered.outcome(row),
        Some(&WithdrawalOutcome::Failed(WithdrawalFailure::Interrupted))
    );
    assert!(recovered.pending(row).is_none());
    assert!(store.withdrawal_clearances().unwrap().is_empty());
    assert_eq!(store.accepted_history().unwrap(), priors);
    assert_eq!(store.retained_report(report.id()).unwrap(), Some(report));
    assert_eq!(
        SubmissionJobRepository::load(&mut store, job.id()).unwrap(),
        Some(job.clone())
    );
    store
        .recover_withdrawals(Timestamp::from_seconds(1006))
        .unwrap();
    assert_eq!(
        store.load_withdrawal(job.id()).unwrap().as_ref(),
        Some(&recovered)
    );
    assert!(
        matches!(
            store.claim_withdrawal(
                &job,
                WithdrawalSelection {
                    row,
                    lifecycle_revision: lifecycle.revision(),
                    withdrawal_revision: None
                },
                Timestamp::from_seconds(1007)
            ),
            Err(tallyline_submission::api::model::SubmissionRepositoryError::Conflict)
        ),
        "a repeated selection predating the interruption must not authorise a second removal"
    );
    let selection = WithdrawalSelection {
        row,
        lifecycle_revision: lifecycle.revision(),
        withdrawal_revision: Some(recovered.revision()),
    };
    store
        .claim_withdrawal(&job, selection, Timestamp::from_seconds(1008))
        .expect("an explicit retry with the displayed interruption is eligible");
    assert_eq!(
        store
            .pending_events()
            .unwrap()
            .iter()
            .filter(|event| event.kind() == OutboxKind::RowWithdrawalChanged)
            .count(),
        1
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_10_r_nf_11__only_the_last_confirmed_accepted_row_withdraws_the_whole_report_once()
{
    use tallyline_reporting::api::model::ReportState;
    use tallyline_submission::api::model::LifecycleRefresh;
    use tallyline_workflows::api::{EventOutbox, OutboxKind, SubmissionLifecycleStore};
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let withdrawal_origin::Origin {
        mut store,
        job,
        report,
        lifecycle,
        receipts,
    } = withdrawal_origin::accepted(&directory.path().join("all.db"));
    let mut previous_revision = None;
    for (index, receipt) in receipts.iter().enumerate() {
        let claim = store
            .claim_withdrawal(
                &job,
                WithdrawalSelection {
                    row: receipt.row(),
                    lifecycle_revision: lifecycle.revision(),
                    withdrawal_revision: previous_revision,
                },
                Timestamp::from_seconds(1004),
            )
            .unwrap();
        let completed =
            WithdrawalResponse::try_removed(claim, receipt.id(), Timestamp::from_seconds(1005))
                .unwrap()
                .complete(&Clock(Timestamp::from_seconds(1006)));
        let saved = store.commit_withdrawal(&completed).unwrap();
        previous_revision = Some(saved.revision());
        assert_eq!(store.commit_withdrawal(&completed).unwrap(), saved);
        let current = store.retained_report(report.id()).unwrap().unwrap();
        assert_eq!(
            current.state(),
            if index == 2 {
                ReportState::Withdrawn
            } else {
                ReportState::Submitted
            }
        );
        assert_eq!(current.rows(), report.rows());
        assert_eq!(current.release_binding(), report.release_binding());
        assert_eq!(current.withdrawn_rows().len(), index + 1);
    }
    let events = store.pending_events().unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|event| event.kind() == OutboxKind::RowWithdrawalChanged)
            .count(),
        3
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| event.kind() == OutboxKind::ReportWithdrawn)
            .count(),
        1
    );
    assert_eq!(store.withdrawal_clearances().unwrap().len(), 3);
    for (refresh, time) in [
        (LifecycleRefresh::Manual, 1062),
        (LifecycleRefresh::Automatic, 1302),
    ] {
        assert!(
            store
                .claim_lifecycle_read(&job, refresh, Timestamp::from_seconds(time))
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(store.load_lifecycle(job.id()).unwrap(), Some(lifecycle));
    assert_eq!(store.pending_events().unwrap(), events);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_10__full_production_withdrawal_allows_a_fresh_unreviewed_correction() {
    use tallyline_reporting::api::ReportRepository;
    use tallyline_reporting::api::model::ReportState;
    use tallyline_shared_kernel::api::model::{CommodityId, ReportId};
    use tallyline_submission::api::SubmissionJobRepository;
    use tallyline_workflows::api::EventOutbox;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let (store, gate) = three_rows::configured_gate(
        &directory.path().join("correction.db"),
        Some("0".parse().unwrap()),
        Some(CommodityId(45)),
    )
    .unwrap();
    let mut origin = withdrawal_origin::release_and_accept(store, gate);
    assert_eq!(origin.report.rows().len(), 4);
    assert_eq!(origin.job.request().rows().len(), 3);
    let placeholder = &origin.report.rows()[3];
    assert!(!placeholder.entered());
    assert!(
        origin
            .report
            .apply_withdrawal(origin.job.id(), placeholder.id(), None)
            .is_err()
    );
    assert!(origin.report.rows()[0].price_confirmation().is_some());
    assert!(origin.report.age_confirmation().is_some());
    for (index, row) in [2, 0, 1].into_iter().enumerate() {
        withdraw(&mut origin, row, Timestamp::from_seconds(1007));
        let withdrawal_origin::Origin {
            store,
            job,
            report,
            receipts,
            ..
        } = &mut origin;
        let current = store.retained_report(report.id()).unwrap().unwrap();
        let events = store.pending_events().unwrap();
        let copy = current.duplicate_as_draft(ReportId(901));
        if index + 1 < receipts.len() {
            assert!(copy.is_err());
            continue;
        }
        let draft = copy.expect("all production rows are withdrawn");
        assert!(current.duplicate_as_draft(current.id()).is_err());
        assert!(current.duplicate_as_draft(ReportId(0)).is_err());
        assert_eq!(draft.id(), ReportId(901));
        assert_eq!(draft.state(), ReportState::Draft);
        assert!(draft.release_binding().is_none());
        assert!(draft.withdrawn_rows().is_empty());
        assert!(draft.age_confirmation().is_none());
        assert!(draft.newer_observation_confirmations().is_empty());
        assert_eq!(draft.key(), report.key());
        assert_eq!(draft.observed_at(), report.observed_at());
        assert_eq!(draft.game_version(), report.game_version());
        assert_eq!(draft.faction_affinity(), report.faction_affinity());
        assert_eq!(draft.rows().len(), report.rows().len());
        for (row, original) in draft.rows().iter().zip(report.rows()) {
            assert_eq!(row.commodity(), original.commodity());
            assert_eq!(row.price(), original.price());
            assert_eq!(row.stock(), original.stock());
            assert_eq!(row.status(), original.status());
            assert!(row.price_confirmation().is_none());
            assert!(row.stock_confirmation().is_none());
            assert!(row.status_confirmation().is_none());
        }
        assert_eq!(store.retained_report(report.id()).unwrap(), Some(current));
        assert_eq!(store.load(job.id()).unwrap().as_ref(), Some(&*job));
        assert!(store.drafts().unwrap().is_empty());
        let attached = draft.attachment().unwrap();
        let original = report.attachment().unwrap();
        assert_eq!(attached.binding(), original.binding());
        assert_eq!(attached.time(), original.time());
        assert!(!attached.preview_confirmed());
        assert!(attached.working_copy().is_none());
        assert!(attached.working_copy_owner().is_none());
        assert_eq!(store.pending_events().unwrap(), events);
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__dry_run_rows_have_no_remote_withdrawal_authority() {
    use tallyline_submission::api::SubmissionJobRepository;
    use tallyline_submission::api::model::{PayloadHash, SubmissionCommand, SubmissionResult};
    use tallyline_workflows::api::ManualReleaseStore;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let (mut store, gate) = support::stored_gate(&directory.path().join("dry-run.db")).unwrap();
    let released = store.release_manual(&gate).unwrap();
    let sending = released
        .job()
        .apply(SubmissionCommand::Begin {
            at: Timestamp::from_seconds(1000),
            payload_hash: PayloadHash::new([8; 32]),
            date_added: Timestamp::from_seconds(900),
        })
        .unwrap();
    store.save(&sending).unwrap();
    let done = sending
        .state()
        .apply(SubmissionCommand::Complete {
            at: Timestamp::from_seconds(1001),
            result: SubmissionResult::DryRunSucceeded,
        })
        .unwrap();
    store.save(&done).unwrap();
    let job = done.state();
    assert!(
        store
            .claim_withdrawal(
                job,
                WithdrawalSelection {
                    row: job.request().rows()[0].id(),
                    lifecycle_revision: 1,
                    withdrawal_revision: None
                },
                Timestamp::from_seconds(1004)
            )
            .is_err()
    );
    assert!(store.load_withdrawal(job.id()).unwrap().is_none());
    assert!(store.withdrawal_clearances().unwrap().is_empty());
    let report = store
        .retained_report(job.request().header().report)
        .unwrap()
        .unwrap();
    let row = job.request().rows()[0].id();
    assert!(
        report
            .apply_withdrawal(job.id(), row, Some(&[row]))
            .is_err()
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__reconstruction_refuses_removal_before_the_verified_acceptance() {
    use tallyline_submission::api::model::{
        StoredWithdrawalIntent, StoredWithdrawalOperation, SubmissionWithdrawal,
    };
    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let origin = withdrawal_origin::accepted(&directory.path().join("restore.db"));
    let operation = StoredWithdrawalOperation {
        intent: StoredWithdrawalIntent {
            operation: 1,
            row: origin.receipts[0].row(),
            admitted_at: Timestamp::from_seconds(1004),
            checked_at: Timestamp::from_seconds(1003),
        },
        outcome: Some(WithdrawalOutcome::Succeeded(Timestamp::from_seconds(899))),
        completed_at: Some(Timestamp::from_seconds(1005)),
        account_checks: Vec::new(),
        acknowledgement: None,
    };
    assert!(SubmissionWithdrawal::reconstitute(&origin.lifecycle, 2, vec![operation]).is_err());
}
