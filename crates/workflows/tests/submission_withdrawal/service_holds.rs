// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Withdrawal refusals block writes independently of the accepted submission.

use super::{Clock, support, withdrawal_origin};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    PayloadHash, SubmissionCommand, SubmissionRepositoryError, SubmissionServiceCause,
    SubmissionWithdrawal, WithdrawalAccountCheck, WithdrawalAcknowledgement, WithdrawalFailure,
    WithdrawalRecovery, WithdrawalResponse, WithdrawalSelection,
};
use tallyline_submission::api::{SubmissionJobRepository, SubmissionServiceFenceRepository};
use tallyline_workflows::api::{ManualReleaseStore, SubmissionWithdrawalStore};

fn refuse(
    origin: &mut withdrawal_origin::Origin,
    failure: WithdrawalFailure,
) -> SubmissionWithdrawal {
    let claim = origin
        .store
        .claim_withdrawal(
            &origin.job,
            WithdrawalSelection {
                row: origin.receipts[0].row(),
                lifecycle_revision: origin.lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .expect("editable receipt");
    let completed =
        WithdrawalResponse::failed(claim, failure).complete(&Clock(Timestamp::from_seconds(1005)));
    origin
        .store
        .commit_withdrawal(&completed)
        .expect("stored refusal")
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__withdrawal_refusal_blocks_both_writes_after_restart_without_changing_delivery()
{
    for (reason, cause) in [
        (
            WithdrawalFailure::ApiChanged,
            SubmissionServiceCause::ApiChanged,
        ),
        (
            WithdrawalFailure::AppToken,
            SubmissionServiceCause::AccountPause,
        ),
        (
            WithdrawalFailure::CheckAccount,
            SubmissionServiceCause::AccountPause,
        ),
        (
            WithdrawalFailure::UpdateRequired(None),
            SubmissionServiceCause::AccountPause,
        ),
    ] {
        let directory = tempfile::tempdir_in(std::env::temp_dir()).expect("test directory");
        let path = directory.path().join("refusal.db");
        let mut origin = withdrawal_origin::accepted(&path);
        let ledger = refuse(&mut origin, reason);
        drop(origin.store);
        let (mut store, gate) = support::stored_gate(&path).expect("second report");
        let fences = store.service_fences().expect("restored service status");
        assert_eq!(fences.len(), 1, "{reason:?}");
        assert_eq!(fences[0].cause(), cause);
        assert_eq!(fences[0].source(), origin.job.id());
        assert_eq!(fences[0].source_revision(), ledger.revision());
        let release = store.release_manual(&gate).expect("separate release");
        let sending = release
            .job()
            .apply(SubmissionCommand::Begin {
                at: Timestamp::from_seconds(1300),
                payload_hash: PayloadHash::new([9; 32]),
                date_added: Timestamp::from_seconds(900),
            })
            .expect("queued submission");
        assert_eq!(
            store.save(&sending),
            Err(SubmissionRepositoryError::Conflict)
        );
        let next = WithdrawalSelection {
            row: origin.receipts[1].row(),
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision: Some(ledger.revision()),
        };
        assert!(matches!(
            store.claim_withdrawal(&origin.job, next, Timestamp::from_seconds(1301)),
            Err(SubmissionRepositoryError::Conflict)
        ));
        assert_eq!(
            store.load_withdrawal(origin.job.id()).expect("ledger"),
            Some(ledger)
        );
        assert_eq!(
            store.load(origin.job.id()).expect("original job"),
            Some(origin.job)
        );
        assert!(store.withdrawal_clearances().expect("cooldowns").is_empty());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__explicit_recovery_only_releases_the_reviewed_removal_without_replaying_it() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_submission::api::model::WithdrawalOutcome;

    let action = WithdrawalRecovery::Acknowledge(WithdrawalAcknowledgement::Confirmed);
    for reason in [WithdrawalFailure::ApiChanged, WithdrawalFailure::AppToken] {
        let directory = tempfile::tempdir_in(std::env::temp_dir()).expect("test directory");
        let path = directory.path().join("recover.db");
        let mut origin = withdrawal_origin::accepted(&path);
        let before = refuse(&mut origin, reason);
        let fence = origin.store.service_fences().expect("pending refusal")[0];
        assert_eq!(
            fence.withdrawal(),
            Some(before.operations()[0].claim().operation())
        );
        let fault = rusqlite::Connection::open(&path).expect("fault connection");
        fault
            .execute_batch(
                "CREATE TRIGGER refuse_ack BEFORE UPDATE ON submission_withdrawals BEGIN
             SELECT RAISE(ABORT,'offline'); END;",
            )
            .expect("enable fault");
        assert_eq!(
            origin.store.recover_withdrawal(fence, action),
            Err(SubmissionRepositoryError::Unavailable)
        );
        assert_eq!(
            origin.store.service_fences().expect("unchanged holds"),
            [fence]
        );
        fault
            .execute_batch("DROP TRIGGER refuse_ack")
            .expect("release fault");
        drop(fault);
        let after = origin
            .store
            .recover_withdrawal(fence, action)
            .expect("explicit recovery");
        assert_eq!(after.revision(), before.revision() + 1);
        assert_eq!(after.operations().len(), 1);
        assert_eq!(
            after.outcome(origin.receipts[0].row()),
            Some(&WithdrawalOutcome::Failed(reason))
        );
        drop(origin.store);
        let mut store = SqliteReferenceCache::open(&path).expect("restart");
        assert!(store.service_fences().expect("resolved hold").is_empty());
        assert_eq!(
            store
                .load_withdrawal(origin.job.id())
                .expect("retained ledger"),
            Some(after.clone())
        );
        assert_eq!(
            store.recover_withdrawal(fence, action),
            Err(SubmissionRepositoryError::Conflict)
        );
        let next = WithdrawalSelection {
            row: origin.receipts[1].row(),
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision: Some(after.revision()),
        };
        let claim = store
            .claim_withdrawal(&origin.job, next, Timestamp::from_seconds(1301))
            .expect("fresh selection after acknowledgement");
        let second = WithdrawalResponse::failed(claim, reason)
            .complete(&Clock(Timestamp::from_seconds(1302)));
        store.commit_withdrawal(&second).expect("second refusal");
        assert_eq!(
            store.recover_withdrawal(fence, action),
            Err(SubmissionRepositoryError::Conflict)
        );
        let newer = store.service_fences().expect("new hold");
        assert_eq!(newer.len(), 1);
        assert_ne!(newer[0].withdrawal(), fence.withdrawal());
        assert_eq!(
            store.load(origin.job.id()).expect("untouched delivery"),
            Some(origin.job)
        );
        assert!(store.withdrawal_clearances().expect("no credit").is_empty());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_sub_12__only_a_checked_account_can_release_the_exact_removal_hold() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;

    let at = Timestamp::from_seconds(1006);
    let confirm = WithdrawalRecovery::Acknowledge(WithdrawalAcknowledgement::Confirmed);
    for check in [
        WithdrawalAccountCheck::Verified(at),
        WithdrawalAccountCheck::Rejected(at),
    ] {
        let directory = tempfile::tempdir_in(std::env::temp_dir()).expect("test directory");
        let path = directory.path().join("account.db");
        let mut origin = withdrawal_origin::accepted(&path);
        let before = refuse(&mut origin, WithdrawalFailure::CheckAccount);
        let hold = origin.store.service_fences().expect("pending check")[0];
        let conflict = Err(SubmissionRepositoryError::Conflict);
        assert_eq!(origin.store.recover_withdrawal(hold, confirm), conflict);
        let early = WithdrawalAccountCheck::Verified(Timestamp::from_seconds(1004));
        assert_eq!(
            origin
                .store
                .recover_withdrawal(hold, WithdrawalRecovery::Check(early)),
            conflict
        );
        assert_eq!(before.account_check_due(at), Some(hold));
        let result = WithdrawalRecovery::Check(check);
        let checked = origin
            .store
            .recover_withdrawal(hold, result)
            .expect("record check");
        assert_eq!(checked.revision(), before.revision() + 1);
        assert_eq!(checked.operations()[0].account_check(), Some(check));
        drop(origin.store);

        let mut store = SqliteReferenceCache::open(&path).expect("restart");
        assert_eq!(
            store
                .load_withdrawal(origin.job.id())
                .expect("validated ledger"),
            Some(checked)
        );
        let current = store.service_fences().expect("hold survives verification")[0];
        assert_ne!(hold, current);
        assert_eq!(store.recover_withdrawal(hold, confirm), conflict);
        assert_eq!(store.recover_withdrawal(current, result), conflict);
        let validated =
            |when| WithdrawalRecovery::Acknowledge(WithdrawalAcknowledgement::Revalidated(when));
        let fresh = validated(Timestamp::from_seconds(1007));
        let action = if matches!(check, WithdrawalAccountCheck::Rejected(_)) {
            assert_eq!(store.recover_withdrawal(current, confirm), conflict);
            assert_eq!(store.recover_withdrawal(current, validated(at)), conflict);
            fresh
        } else {
            assert_eq!(store.recover_withdrawal(current, fresh), conflict);
            confirm
        };
        let resumed = store
            .recover_withdrawal(current, action)
            .expect("explicit recovery");
        assert_eq!(resumed.revision(), before.revision() + 2);
        assert_eq!(resumed.operations().len(), 1);
        assert_eq!(
            resumed.account_check_due(Timestamp::from_seconds(9999)),
            None
        );
        drop(store);
        let mut store = SqliteReferenceCache::open(&path).expect("reopen after recovery");
        assert!(
            store
                .service_fences()
                .expect("released after restart")
                .is_empty()
        );
        assert_eq!(
            store
                .load_withdrawal(origin.job.id())
                .expect("saved evidence"),
            Some(resumed)
        );
        assert_eq!(
            store.load(origin.job.id()).expect("original delivery"),
            Some(origin.job)
        );
        assert!(store.withdrawal_clearances().expect("no credit").is_empty());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__unavailable_key_reads_wait_from_each_result_even_after_restart() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;

    let dir = tempfile::tempdir_in(std::env::temp_dir()).expect("test directory");
    let path = dir.path().join("retry.db");
    let mut origin = withdrawal_origin::accepted(&path);
    let mut history = refuse(&mut origin, WithdrawalFailure::CheckAccount);
    drop(origin.store);
    let at = Timestamp::from_seconds;
    for when in [1010, 1920] {
        let mut store = SqliteReferenceCache::open(&path).expect("restart");
        let hold = history
            .account_check_due(at(when))
            .expect("key read is due");
        let delayed = WithdrawalAccountCheck::Unavailable(at(when));
        let waiting = store
            .recover_withdrawal(hold, WithdrawalRecovery::Check(delayed))
            .expect("record unavailability");
        assert_eq!(waiting.revision(), history.revision() + 1);
        drop(store);
        let mut store = SqliteReferenceCache::open(&path).expect("restore timeout");
        history = store
            .load_withdrawal(origin.job.id())
            .expect("ledger")
            .expect("history");
        assert_eq!(history, waiting);
        let current = store.service_fences().expect("still held")[0];
        let early = at(when + 899);
        assert_eq!(history.account_check_due(early), None);
        assert_eq!(history.account_check_due(at(when + 900)), Some(current));
        assert_eq!(
            store.recover_withdrawal(
                current,
                WithdrawalRecovery::Check(WithdrawalAccountCheck::Verified(early))
            ),
            Err(SubmissionRepositoryError::Conflict)
        );
        assert_eq!(
            store.recover_withdrawal(
                current,
                WithdrawalRecovery::Acknowledge(WithdrawalAcknowledgement::Confirmed)
            ),
            Err(SubmissionRepositoryError::Conflict)
        );
    }
    let mut store = SqliteReferenceCache::open(&path).expect("restart before verification");
    let hold = history
        .account_check_due(at(2820))
        .expect("due at the boundary");
    let verified = WithdrawalAccountCheck::Verified(at(2820));
    let checked = store
        .recover_withdrawal(hold, WithdrawalRecovery::Check(verified))
        .expect("check");
    assert_eq!(checked.account_check_due(at(9999)), None);
    assert_eq!(
        store
            .load_withdrawal(origin.job.id())
            .expect("after retries"),
        Some(checked)
    );
    assert_eq!(
        store.service_fences().expect("manual recovery only").len(),
        1
    );
}
