// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owned remote withdrawal evidence retained until its atomic local completion.

use crate::api::model::{InvalidSubmission, WithdrawalClaim};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{ReleaseVersion, Timestamp};

/// A bounded withdrawal failure that never grants cooldown clearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithdrawalFailure {
    /// Admission, credentials or transport were unavailable.
    Unavailable,
    /// The app token was missing or refused.
    AppToken,
    /// The account requires a read-only key check.
    CheckAccount,
    /// The installed version was refused.
    UpdateRequired(Option<ReleaseVersion>),
    /// This report type is not currently accepted.
    AcceptanceClosed,
    /// The shared daily token quota was exhausted.
    DailyQuota,
    /// The service limited the request rate.
    RateLimited,
    /// An HTML 404 indicates that the write endpoint changed.
    ApiChanged,
    /// The response was malformed or unrelated.
    InvalidResponse,
    /// Absence does not establish successful removal.
    NotFound,
    /// Consolidation prevents ordinary withdrawal.
    Consolidated,
    /// Dispatch may have completed without a usable answer.
    Uncertain,
    /// Restart interrupted an independently claimed operation.
    Interrupted,
}
/// A durable per-row remote result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WithdrawalOutcome {
    /// Matching positive removal evidence with its returned time.
    Succeeded(Timestamp),
    /// A bounded failure requiring a new explicit user admission.
    Failed(WithdrawalFailure),
}
/// One response owns its exact durable operation authority.
pub struct WithdrawalResponse {
    claim: WithdrawalClaim,
    outcome: WithdrawalOutcome,
}
impl WithdrawalResponse {
    /// Validates matching positive removal identity and timestamp.
    ///
    /// # Errors
    /// Refuses another ID or a removal preceding the accepted origin.
    pub fn try_removed(
        claim: WithdrawalClaim,
        id: u64,
        at: Timestamp,
    ) -> Result<Self, InvalidSubmission> {
        if id != claim.receipt().id() || at < claim.receipt().date_added() {
            return Err(InvalidSubmission);
        }
        Ok(Self {
            claim,
            outcome: WithdrawalOutcome::Succeeded(at),
        })
    }
    /// Retains an exact failed operation without fabricating positive evidence.
    #[must_use]
    pub fn failed(claim: WithdrawalClaim, failure: WithdrawalFailure) -> Self {
        Self {
            claim,
            outcome: WithdrawalOutcome::Failed(failure),
        }
    }
    /// Borrows the original durable operation.
    #[must_use]
    pub const fn claim(&self) -> &WithdrawalClaim {
        &self.claim
    }
    /// Seals observed completion once before any local save attempt.
    #[must_use]
    pub fn complete(self, clock: &dyn Clock) -> CompletedWithdrawal {
        self.complete_for_release(clock, None)
    }

    /// Binds a version refusal to the build that actually dispatched the request.
    #[must_use]
    pub fn complete_for_release(
        self,
        clock: &dyn Clock,
        version: Option<ReleaseVersion>,
    ) -> CompletedWithdrawal {
        let outcome = match self.outcome {
            WithdrawalOutcome::Failed(WithdrawalFailure::UpdateRequired(_)) => {
                WithdrawalOutcome::Failed(WithdrawalFailure::UpdateRequired(version))
            }
            other @ (WithdrawalOutcome::Succeeded(_) | WithdrawalOutcome::Failed(_)) => other,
        };
        CompletedWithdrawal {
            claim: self.claim,
            outcome,
            checked_at: clock.now(),
        }
    }
}
/// Sealed completion whose persistence retry performs no HTTP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedWithdrawal {
    claim: WithdrawalClaim,
    outcome: WithdrawalOutcome,
    checked_at: Timestamp,
}
impl CompletedWithdrawal {
    /// Borrows the exact operation.
    #[must_use]
    pub const fn claim(&self) -> &WithdrawalClaim {
        &self.claim
    }
    /// Borrows the sealed remote result.
    #[must_use]
    pub const fn outcome(&self) -> &WithdrawalOutcome {
        &self.outcome
    }
    /// Returns the original controller-observed completion time.
    #[must_use]
    pub const fn checked_at(&self) -> Timestamp {
        self.checked_at
    }
}
