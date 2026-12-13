// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic row withdrawal intent, completion, Report, prior and clearance persistence.

use crate::api::SqliteReferenceCache;
use rusqlite::TransactionBehavior;
use std::collections::BTreeMap;
use tallyline_shared_kernel::api::model::{EventId, EventSource, Timestamp};
use tallyline_submission::api::model::{
    CompletedWithdrawal, JobId, SubmissionJob, SubmissionRepositoryError, SubmissionServiceFence,
    SubmissionWithdrawal, TokenAdmission, WithdrawalClaim, WithdrawalClearance, WithdrawalFailure,
    WithdrawalOutcome, WithdrawalRecovery, WithdrawalResponse, WithdrawalSelection,
};
use tallyline_workflows::api::SubmissionWithdrawalStore;
fn invalid<T>(_: T) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Invalid
}
fn unavailable(_: rusqlite::Error) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Unavailable
}
fn event(
    connection: &rusqlite::Connection,
    job: JobId,
    revision: u64,
) -> Result<(), SubmissionRepositoryError> {
    crate::queue::outbox(
        connection,
        "submission_withdrawal",
        EventId::new(EventSource::SubmissionWithdrawal, job.0, revision)
            .ok_or(SubmissionRepositoryError::Invalid)?,
        "row_changed",
    )
}
struct RecoveryClock(Timestamp);
impl tallyline_shared_kernel::api::Clock for RecoveryClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}
impl SubmissionWithdrawalStore for SqliteReferenceCache {
    fn load_withdrawal(
        &mut self,
        job: JobId,
    ) -> Result<Option<SubmissionWithdrawal>, SubmissionRepositoryError> {
        if !crate::withdrawal_record::exists(&self.connection, job)? {
            return Ok(None);
        }
        let (source, released) = crate::lifecycle_source::load_with_release(&self.connection, job)?;
        crate::withdrawal_record::load(&self.connection, &source, &released)
    }
    fn claim_withdrawal_with_admission(
        &mut self,
        job: &SubmissionJob,
        selection: WithdrawalSelection,
        at: Timestamp,
        admission: &TokenAdmission,
    ) -> Result<(SubmissionWithdrawal, WithdrawalClaim), SubmissionRepositoryError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        if !crate::authenticated_quota::allows(&transaction, admission)? {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let (source, released) =
            crate::lifecycle_source::load_with_release(&transaction, job.id())?;
        if source.source() != job {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let lifecycle = crate::lifecycle_record::load(&transaction, &source)?
            .ok_or(SubmissionRepositoryError::Invalid)?;
        if lifecycle.revision() != selection.lifecycle_revision {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let current = crate::withdrawal_record::load(&transaction, &source, &released)?;
        let expected = current.as_ref().map(SubmissionWithdrawal::revision);
        if expected != selection.withdrawal_revision {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let (next, claim) = current
            .unwrap_or_default()
            .claim(&lifecycle, selection.row, at)
            .map_err(invalid)?;
        crate::withdrawal_record::save(&transaction, &source, &next, expected)?;
        transaction.commit().map_err(unavailable)?;
        Ok((next, claim))
    }
    fn commit_withdrawal(
        &mut self,
        completed: &CompletedWithdrawal,
    ) -> Result<SubmissionWithdrawal, SubmissionRepositoryError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let claim = completed.claim();
        let (source, released) =
            crate::lifecycle_source::load_with_release(&transaction, claim.job())?;
        if !claim.matches_job(source.source()) || !source.receipts().contains(claim.receipt()) {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let (report, ledger) =
            crate::withdrawal_record::load_with_report(&transaction, &source, &released)?;
        let current = ledger.ok_or(SubmissionRepositoryError::Invalid)?;
        let next = current.completed(completed).map_err(invalid)?;
        if next == current {
            return Ok(current);
        }
        if matches!(completed.outcome(), WithdrawalOutcome::Succeeded(_)) {
            let history = crate::accepted_priors::load(&transaction).map_err(invalid)?;
            let projected =
                tallyline_workflows::api::withdrawal_prior_history(&source, &history, claim.row())
                    .map_err(invalid)?;
            crate::accepted_priors::save_projection(&transaction, &history, &projected)
                .map_err(invalid)?;
            let accepted = tallyline_workflows::api::complete_withdrawal_rows(source.source());
            let change = report
                .apply_withdrawal(source.job(), claim.row(), accepted.as_deref())
                .map_err(invalid)?;
            crate::queue::save_report(&transaction, change.state(), report.version())?;
            crate::queue::report_events(&transaction, change.events())?;
        }
        crate::withdrawal_record::save(&transaction, &source, &next, Some(current.revision()))?;
        event(&transaction, source.job(), next.revision())?;
        transaction.commit().map_err(unavailable)?;
        Ok(next)
    }
    fn recover_withdrawal(
        &mut self,
        fence: SubmissionServiceFence,
        recovery: WithdrawalRecovery,
    ) -> Result<SubmissionWithdrawal, SubmissionRepositoryError> {
        if fence.withdrawal().is_none() {
            return Err(SubmissionRepositoryError::Conflict);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let (source, released) =
            crate::lifecycle_source::load_with_release(&transaction, fence.source())?;
        let current = crate::withdrawal_record::load(&transaction, &source, &released)?
            .ok_or(SubmissionRepositoryError::Conflict)?;
        let next = current
            .recover(fence, recovery)
            .map_err(|_| SubmissionRepositoryError::Conflict)?;
        crate::withdrawal_record::save(&transaction, &source, &next, Some(current.revision()))?;
        event(&transaction, source.job(), next.revision())?;
        transaction.commit().map_err(unavailable)?;
        Ok(next)
    }

    fn withdrawal_clearances(
        &mut self,
    ) -> Result<Vec<WithdrawalClearance>, SubmissionRepositoryError> {
        crate::withdrawal_record::clearances(&self.connection)
    }
    fn recover_withdrawals(
        &mut self,
        at: Timestamp,
    ) -> Result<BTreeMap<JobId, SubmissionWithdrawal>, SubmissionRepositoryError> {
        let mut ledgers = BTreeMap::new();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        for job in crate::withdrawal_record::jobs(&transaction)? {
            let (source, released) = crate::lifecycle_source::load_with_release(&transaction, job)?;
            let current = crate::withdrawal_record::load(&transaction, &source, &released)?
                .ok_or(SubmissionRepositoryError::Invalid)?;
            let revision = current.revision();
            let pending = current
                .operations()
                .iter()
                .filter(|operation| operation.outcome().is_none())
                .map(|operation| {
                    WithdrawalResponse::failed(
                        operation.claim().clone(),
                        WithdrawalFailure::Interrupted,
                    )
                    .complete(&RecoveryClock(at))
                })
                .collect::<Vec<_>>();
            let mut next = current;
            for completed in pending {
                next = next.completed(&completed).map_err(invalid)?;
            }
            if next.revision() != revision {
                crate::withdrawal_record::save(&transaction, &source, &next, Some(revision))?;
                event(&transaction, job, next.revision())?;
            }
            ledgers.insert(job, next);
        }
        transaction.commit().map_err(unavailable)?;
        Ok(ledgers)
    }
}
