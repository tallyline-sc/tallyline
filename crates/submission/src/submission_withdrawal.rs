// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent durable row operations and exact source-specific cooldown clearance.

use crate::api::model::{
    CompletedWithdrawal, InvalidSubmission, JobId, RefusalCheck, StoredWithdrawalIntent,
    SubmissionJob, SubmissionLifecycle, SubmissionServiceFence, VerifiedUexReport,
    WithdrawalAccountCheck, WithdrawalAcknowledgement, WithdrawalClaim, WithdrawalFailure,
    WithdrawalOutcome, WithdrawalRecovery,
};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};

/// Persistence-only independently claimed row operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredWithdrawalOperation {
    /// Original intent authority.
    pub intent: StoredWithdrawalIntent,
    /// Retained result, absent only while interrupted or pending.
    pub outcome: Option<WithdrawalOutcome>,
    /// Original observed completion time.
    pub completed_at: Option<Timestamp>,
    /// Ordered key-only reads for this refusal.
    pub account_checks: Vec<WithdrawalAccountCheck>,
    /// Explicit recovery evidence for this refusal.
    pub acknowledgement: Option<WithdrawalAcknowledgement>,
}
/// One validated operation retained in admission order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithdrawalOperation {
    claim: WithdrawalClaim,
    outcome: Option<WithdrawalOutcome>,
    completed_at: Option<Timestamp>,
    account_checks: Vec<WithdrawalAccountCheck>,
    acknowledgement: Option<WithdrawalAcknowledgement>,
}
impl WithdrawalOperation {
    /// Borrows immutable operation authority.
    #[must_use]
    pub const fn claim(&self) -> &WithdrawalClaim {
        &self.claim
    }
    /// Borrows a committed remote outcome.
    #[must_use]
    pub const fn outcome(&self) -> Option<&WithdrawalOutcome> {
        self.outcome.as_ref()
    }
    /// Returns original completion time.
    #[must_use]
    pub const fn completed_at(&self) -> Option<Timestamp> {
        self.completed_at
    }
    /// Borrows the ordered results used to restore retry deadlines.
    #[must_use]
    pub fn account_checks(&self) -> &[WithdrawalAccountCheck] {
        &self.account_checks
    }

    /// Returns the latest result of the key-only read, if available.
    #[must_use]
    pub fn account_check(&self) -> Option<WithdrawalAccountCheck> {
        self.account_checks.last().copied()
    }

    fn account_check_due(&self, at: Timestamp) -> bool {
        let Some(ended) = self.completed_at else {
            return false;
        };
        let previous = match self.account_check() {
            None => None,
            Some(WithdrawalAccountCheck::Unavailable(checked)) => Some(checked),
            Some(WithdrawalAccountCheck::Verified(_) | WithdrawalAccountCheck::Rejected(_)) => {
                return false;
            }
        };
        matches!(
            self.outcome,
            Some(WithdrawalOutcome::Failed(WithdrawalFailure::CheckAccount))
        ) && self.acknowledgement.is_none()
            && RefusalCheck::pending_account(ended).due(at, previous)
    }

    fn record_check(&mut self, check: WithdrawalAccountCheck) -> Result<(), InvalidSubmission> {
        if !self.account_check_due(check.checked_at()) {
            return Err(InvalidSubmission);
        }
        self.account_checks.push(check);
        Ok(())
    }

    /// Returns the evidence that lifted this operation's hold.
    #[must_use]
    pub const fn acknowledgement(&self) -> Option<WithdrawalAcknowledgement> {
        self.acknowledgement
    }

    /// Checks recovery evidence without changing the durable hold.
    #[must_use]
    pub fn allows_acknowledgement(&self, evidence: WithdrawalAcknowledgement) -> bool {
        if self.acknowledgement.is_some() {
            return false;
        }
        match (&self.outcome, evidence) {
            (
                Some(WithdrawalOutcome::Failed(WithdrawalFailure::CheckAccount)),
                WithdrawalAcknowledgement::Confirmed,
            ) => matches!(
                self.account_check(),
                Some(WithdrawalAccountCheck::Verified(_))
            ),
            (
                Some(WithdrawalOutcome::Failed(WithdrawalFailure::CheckAccount)),
                WithdrawalAcknowledgement::Revalidated(at),
            ) => {
                matches!(self.account_check(), Some(WithdrawalAccountCheck::Rejected(checked)) if at > checked)
            }
            (
                Some(WithdrawalOutcome::Failed(WithdrawalFailure::UpdateRequired(Some(origin)))),
                WithdrawalAcknowledgement::Updated(current),
            ) => current > *origin,
            (
                Some(WithdrawalOutcome::Failed(
                    WithdrawalFailure::ApiChanged | WithdrawalFailure::AppToken,
                )),
                WithdrawalAcknowledgement::Confirmed,
            ) => true,
            _ => false,
        }
    }

    fn acknowledge(
        &mut self,
        evidence: WithdrawalAcknowledgement,
    ) -> Result<(), InvalidSubmission> {
        if !self.allows_acknowledgement(evidence) {
            return Err(InvalidSubmission);
        }
        self.acknowledgement = Some(evidence);
        Ok(())
    }

    /// Returns persistence fields without changing retained proof.
    #[must_use]
    pub fn stored(&self) -> StoredWithdrawalOperation {
        StoredWithdrawalOperation {
            intent: self.claim.stored(),
            outcome: self.outcome.clone(),
            completed_at: self.completed_at,
            account_checks: self.account_checks.clone(),
            acknowledgement: self.acknowledgement,
        }
    }
}
/// Validated successful evidence clearing only its exact origin contribution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithdrawalClearance {
    claim: WithdrawalClaim,
    completed_at: Timestamp,
}
impl WithdrawalClearance {
    /// Returns the single submission whose cooldown contribution can be cleared.
    #[must_use]
    pub const fn job(&self) -> JobId {
        self.claim.job()
    }
    /// Clears only the matching job, attempt and verified released row after completion.
    #[must_use]
    pub fn clears(&self, job: &SubmissionJob, row: RowId, now: Timestamp) -> bool {
        self.completed_at <= now
            && self.claim.admitted_at() <= now
            && self.claim.row() == row
            && self.claim.matches_job(job)
    }
}
/// Independently versioned operation history belonging to one immutable submission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmissionWithdrawal {
    revision: u64,
    operations: Vec<WithdrawalOperation>,
}
impl SubmissionWithdrawal {
    /// Restores ordered operations against current compatible source proofs.
    ///
    /// # Errors
    /// Refuses duplicate or reordered identities, invalid result pairs and success replay attempts.
    pub fn reconstitute(
        source: &SubmissionLifecycle,
        revision: u64,
        stored: Vec<StoredWithdrawalOperation>,
    ) -> Result<Self, InvalidSubmission> {
        let mut next = Self::default();
        for value in stored {
            if value.intent.operation
                != u64::try_from(next.operations.len())
                    .map_err(|_| InvalidSubmission)?
                    .checked_add(1)
                    .ok_or(InvalidSubmission)?
                || value.outcome.is_some() != value.completed_at.is_some()
                || next.operations.iter().any(|old| {
                    old.claim.row() == value.intent.row
                        && (old.outcome.is_none()
                            || matches!(
                                old.outcome,
                                Some(
                                    WithdrawalOutcome::Succeeded(_)
                                        | WithdrawalOutcome::Failed(
                                            crate::api::model::WithdrawalFailure::Consolidated
                                        )
                                )
                            ))
                })
            {
                return Err(InvalidSubmission);
            }
            let claim = WithdrawalClaim::restore(source, &value.intent)?;
            if matches!(value.outcome, Some(WithdrawalOutcome::Succeeded(at)) if at < claim.receipt().date_added())
            {
                return Err(InvalidSubmission);
            }
            let mut operation = WithdrawalOperation {
                claim,
                outcome: value.outcome,
                completed_at: value.completed_at,
                account_checks: Vec::new(),
                acknowledgement: None,
            };
            for check in value.account_checks {
                operation.record_check(check)?;
            }
            if let Some(evidence) = value.acknowledgement {
                operation.acknowledge(evidence)?;
            }
            let changes = 1
                + u64::from(operation.outcome.is_some())
                + u64::try_from(operation.account_checks.len()).map_err(|_| InvalidSubmission)?
                + u64::from(operation.acknowledgement.is_some());
            next.revision = next
                .revision
                .checked_add(changes)
                .ok_or(InvalidSubmission)?;
            next.operations.push(operation);
        }
        if next.revision != revision {
            return Err(InvalidSubmission);
        }
        Ok(next)
    }
    /// Returns the independent ledger version.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }
    /// Borrows all retained operation attempts.
    #[must_use]
    pub fn operations(&self) -> &[WithdrawalOperation] {
        &self.operations
    }
    /// Derives service holds from the exact retained removal refusals.
    pub fn service_fences(&self) -> impl Iterator<Item = SubmissionServiceFence> + '_ {
        self.operations.iter().filter_map(|operation| {
            SubmissionServiceFence::for_withdrawal(operation, self.revision)
        })
    }

    /// Borrows the exact operation responsible for a current hold.
    #[must_use]
    pub fn held_operation(&self, fence: SubmissionServiceFence) -> Option<&WithdrawalOperation> {
        self.operations.iter().find(|operation| {
            SubmissionServiceFence::for_withdrawal(operation, self.revision) == Some(fence)
        })
    }

    /// Selects the first committed refusal that needs a key-only account read.
    #[must_use]
    pub fn account_check_due(&self, at: Timestamp) -> Option<SubmissionServiceFence> {
        let operation = self
            .operations
            .iter()
            .find(|operation| operation.account_check_due(at))?;
        SubmissionServiceFence::for_withdrawal(operation, self.revision)
    }

    /// Records one recovery step while preserving the original failed operation.
    ///
    /// # Errors
    /// Refuses stale versions, unrelated evidence and actions requiring another check.
    pub fn recover(
        &self,
        fence: SubmissionServiceFence,
        recovery: WithdrawalRecovery,
    ) -> Result<Self, InvalidSubmission> {
        let mut next = self.clone();
        let operation = next
            .operations
            .iter_mut()
            .find(|operation| {
                SubmissionServiceFence::for_withdrawal(operation, self.revision) == Some(fence)
            })
            .ok_or(InvalidSubmission)?;
        match recovery {
            WithdrawalRecovery::Check(check) => operation.record_check(check)?,
            WithdrawalRecovery::Acknowledge(evidence) => operation.acknowledge(evidence)?,
        }
        next.revision = next.revision.checked_add(1).ok_or(InvalidSubmission)?;
        Ok(next)
    }

    /// Checks for a confirmed removal of this exact receipt and released attempt.
    #[must_use]
    pub fn removed(&self, job: &SubmissionJob, receipt: &VerifiedUexReport) -> bool {
        self.operations.iter().any(|operation| {
            matches!(operation.outcome(), Some(WithdrawalOutcome::Succeeded(_)))
                && operation.claim.receipt() == receipt
                && operation.claim.matches_job(job)
        })
    }

    /// Borrows the outstanding exact row operation.
    #[must_use]
    pub fn pending(&self, row: RowId) -> Option<&WithdrawalClaim> {
        self.operations
            .iter()
            .find(|operation| operation.claim.row() == row && operation.outcome.is_none())
            .map(|operation| &operation.claim)
    }
    /// Borrows the latest committed result for a row.
    #[must_use]
    pub fn outcome(&self, row: RowId) -> Option<&WithdrawalOutcome> {
        self.operations
            .iter()
            .rev()
            .find(|operation| operation.claim.row() == row)
            .and_then(|operation| operation.outcome.as_ref())
    }
    /// Excludes active, successfully removed and consolidated rows from new attempts.
    #[must_use]
    pub fn allows_attempt(&self, row: RowId) -> bool {
        self.pending(row).is_none()
            && !matches!(
                self.outcome(row),
                Some(
                    WithdrawalOutcome::Succeeded(_)
                        | WithdrawalOutcome::Failed(WithdrawalFailure::Consolidated)
                )
            )
    }
    /// Appends one explicit eligible row intent before remote dispatch.
    ///
    /// # Errors
    /// Refuses an outstanding or successful row operation and invalid eligibility.
    pub fn claim(
        &self,
        source: &SubmissionLifecycle,
        row: RowId,
        at: Timestamp,
    ) -> Result<(Self, WithdrawalClaim), InvalidSubmission> {
        if !self.allows_attempt(row) {
            return Err(InvalidSubmission);
        }
        let number = u64::try_from(self.operations.len())
            .map_err(|_| InvalidSubmission)?
            .checked_add(1)
            .ok_or(InvalidSubmission)?;
        let claim = WithdrawalClaim::try_new(number, source, row, at)?;
        let mut next = self.clone();
        next.revision = next.revision.checked_add(1).ok_or(InvalidSubmission)?;
        next.operations.push(WithdrawalOperation {
            claim: claim.clone(),
            outcome: None,
            completed_at: None,
            account_checks: Vec::new(),
            acknowledgement: None,
        });
        Ok((next, claim))
    }
    /// Commits or idempotently reconciles one sealed operation result.
    ///
    /// # Errors
    /// Refuses another intent, conflicting result or changed immutable proof.
    pub fn completed(&self, completed: &CompletedWithdrawal) -> Result<Self, InvalidSubmission> {
        let mut next = self.clone();
        let operation = next
            .operations
            .iter_mut()
            .find(|operation| operation.claim == *completed.claim())
            .ok_or(InvalidSubmission)?;
        if let Some(outcome) = &operation.outcome {
            if outcome == completed.outcome()
                && operation.completed_at == Some(completed.checked_at())
            {
                return Ok(self.clone());
            }
            return Err(InvalidSubmission);
        }
        operation.outcome = Some(completed.outcome().clone());
        operation.completed_at = Some(completed.checked_at());
        next.revision = next.revision.checked_add(1).ok_or(InvalidSubmission)?;
        Ok(next)
    }
    /// Returns exact successful origin contributions without altering submission history.
    #[must_use]
    pub fn clearances(&self) -> Vec<WithdrawalClearance> {
        self.operations
            .iter()
            .filter_map(
                |operation| match (&operation.outcome, operation.completed_at) {
                    (Some(WithdrawalOutcome::Succeeded(_)), Some(completed_at)) => {
                        Some(WithdrawalClearance {
                            claim: operation.claim.clone(),
                            completed_at,
                        })
                    }
                    _ => None,
                },
            )
            .collect()
    }
}
