// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable applicable service blocks independent of the originating Report phase.

use crate::api::model::{
    JobId, JobPhase, NotProcessed, SubmissionHoldReason, SubmissionJob, SubmissionRepositoryError,
    SubmissionResult, TokenScope, WithdrawalFailure, WithdrawalOperation, WithdrawalOperationId,
    WithdrawalOutcome,
};

/// A service refusal that holds applicable submission work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmissionServiceCause {
    /// The shared app-token daily quota is exhausted.
    DailyQuota,
    /// The account or app-token recovery decision requires explicit acknowledgement.
    AccountPause,
    /// The configured write endpoint no longer exists.
    ApiChanged,
}
/// A durable service block bound to its exact committed originating answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubmissionServiceFence {
    cause: SubmissionServiceCause,
    source: JobId,
    source_revision: u64,
    withdrawal: Option<WithdrawalOperationId>,
    scope: Option<TokenScope>,
    reset: Option<tallyline_shared_kernel::api::model::Timestamp>,
}
impl SubmissionServiceFence {
    /// Accepts only a positive committed source identity and revision.
    #[must_use]
    pub const fn new(
        cause: SubmissionServiceCause,
        source: JobId,
        source_revision: u64,
    ) -> Option<Self> {
        if source.0 == 0 || source_revision == 0 {
            return None;
        }
        Some(Self {
            cause,
            source,
            source_revision,
            withdrawal: None,
            scope: None,
            reset: None,
        })
    }
    pub(crate) fn for_withdrawal(operation: &WithdrawalOperation, revision: u64) -> Option<Self> {
        if operation.acknowledgement().is_some() {
            return None;
        }
        let Some(WithdrawalOutcome::Failed(failure)) = operation.outcome() else {
            return None;
        };
        let cause = match failure {
            WithdrawalFailure::ApiChanged => SubmissionServiceCause::ApiChanged,
            WithdrawalFailure::AppToken
            | WithdrawalFailure::CheckAccount
            | WithdrawalFailure::UpdateRequired(_) => SubmissionServiceCause::AccountPause,
            WithdrawalFailure::Unavailable
            | WithdrawalFailure::AcceptanceClosed
            | WithdrawalFailure::DailyQuota
            | WithdrawalFailure::RateLimited
            | WithdrawalFailure::InvalidResponse
            | WithdrawalFailure::NotFound
            | WithdrawalFailure::Consolidated
            | WithdrawalFailure::Uncertain
            | WithdrawalFailure::Interrupted => return None,
        };
        let mut fence = Self::new(cause, operation.claim().job(), revision)?;
        fence.withdrawal = Some(operation.claim().operation());
        Some(fence)
    }

    /// Returns the exact removal operation for a withdrawal hold.
    #[must_use]
    pub const fn withdrawal(self) -> Option<WithdrawalOperationId> {
        self.withdrawal
    }

    /// Adds proven token association and usable reset metadata without changing its source.
    #[must_use]
    pub fn with_quota_metadata(
        mut self,
        scope: Option<TokenScope>,
        reset: Option<tallyline_shared_kernel::api::model::Timestamp>,
    ) -> Option<Self> {
        if self.cause != SubmissionServiceCause::DailyQuota {
            return None;
        }
        self.scope = scope;
        self.reset = reset;
        Some(self)
    }
    /// Returns the reset only when the original response supplied a usable future instant.
    #[must_use]
    pub const fn quota_reset(self) -> Option<tallyline_shared_kernel::api::model::Timestamp> {
        self.reset
    }
    /// Returns the protected token association, absent for legacy or unproven input.
    #[must_use]
    pub const fn token_scope(self) -> Option<TokenScope> {
        self.scope
    }
    /// Retains global causes while accepting exact protected inequality evidence for quota.
    #[must_use]
    pub fn blocks_admission(self, proof: &crate::api::model::TokenAdmission) -> bool {
        self.cause != SubmissionServiceCause::DailyQuota
            || self.scope.is_none_or(|scope| !proof.proves_distinct(scope))
    }
    /// Verifies a submission refusal against its immutable originating job history.
    #[must_use]
    pub fn matches_source(self, job: &SubmissionJob) -> bool {
        if self.withdrawal.is_some() || self.source != job.id() || job.service_pause_acknowledged()
        {
            return false;
        }
        let expected = if self.cause == SubmissionServiceCause::AccountPause
            && job
                .attempts()
                .last()
                .and_then(|attempt| attempt.account_evidence())
                .is_some()
        {
            job.attempts()
                .last()
                .and_then(|attempt| attempt.account_evidence())
                .and_then(|evidence| evidence.origin_revision())
        } else {
            match job.phase() {
                JobPhase::Held
                | JobPhase::Paused
                | JobPhase::PartiallyAccepted
                | JobPhase::OutcomeUnknown
                | JobPhase::Rejected => Some(job.revision()),
                JobPhase::Cancelled | JobPhase::Returned => job.revision().checked_sub(1),
                JobPhase::Queued | JobPhase::Sending | JobPhase::Succeeded => None,
            }
        };
        expected == Some(self.source_revision)
            && match self.cause {
                SubmissionServiceCause::AccountPause => job
                    .result()
                    .and_then(SubmissionResult::account_pause)
                    .is_some(),
                SubmissionServiceCause::DailyQuota => matches!(
                    job.result(),
                    Some(SubmissionResult::NotProcessed(
                        NotProcessed::DailyQuota | NotProcessed::DailyQuotaUntil(_)
                    ))
                ),
                SubmissionServiceCause::ApiChanged => matches!(
                    job.result(),
                    Some(SubmissionResult::Held(SubmissionHoldReason::ApiChanged))
                ),
            }
    }
    /// Returns the service-wide reason without credential or account data.
    #[must_use]
    pub const fn cause(self) -> SubmissionServiceCause {
        self.cause
    }
    /// Returns the immutable job identity of the originating answer.
    #[must_use]
    pub const fn source(self) -> JobId {
        self.source
    }
    /// Returns the committed revision within the submission or withdrawal history.
    #[must_use]
    pub const fn source_revision(self) -> u64 {
        self.source_revision
    }
}
/// Reads durable global service blocks through the submission persistence boundary.
pub trait SubmissionServiceFenceRepository {
    /// Loads every active service block; absence cannot replace a failed read.
    ///
    /// # Errors
    /// Refuses corrupt source identities or unavailable storage.
    fn service_fences(&mut self) -> Result<Vec<SubmissionServiceFence>, SubmissionRepositoryError>;
}
