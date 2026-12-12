// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only recovery of a committed refusal.

use super::submission_job::{JobPhase, SubmissionJob};
use super::submission_result::{SubmissionPauseReason, SubmissionResult};
use crate::submission_account_evidence::SubmissionAccountCheck;
use std::time::Duration;
use tallyline_shared_kernel::api::model::Timestamp;

const RECHECK_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// A read permitted for a refused attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefusalRead {
    /// Validate the account without an application token.
    Account,
    /// Look for matching receipts under the application token quota.
    Receipt,
}

/// A refusal read and its earliest start without a prior local check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefusalCheck {
    kind: RefusalRead,
    earliest: Timestamp,
}

impl RefusalCheck {
    pub(crate) const fn pending_account(earliest: Timestamp) -> Self {
        Self {
            kind: RefusalRead::Account,
            earliest,
        }
    }

    /// Returns the selected operation.
    #[must_use]
    pub const fn kind(self) -> RefusalRead {
        self.kind
    }

    /// Tests the deadline using the last read of this kind for the same attempt.
    #[must_use]
    pub fn due(self, now: Timestamp, previous: Option<Timestamp>) -> bool {
        now >= self.earliest
            && previous.is_none_or(|at| {
                at.checked_add(RECHECK_INTERVAL)
                    .is_some_and(|next| next <= now)
            })
    }
}

impl SubmissionJob {
    /// Lists eligible reads in order of preference without authorising another submission.
    pub fn refusal_checks(&self) -> impl Iterator<Item = RefusalCheck> {
        [RefusalRead::Receipt, RefusalRead::Account]
            .into_iter()
            .filter_map(|kind| self.refusal_check(kind))
    }

    /// Checks the operation against the current refusal and the latest committed attempt.
    #[must_use]
    pub fn refusal_check(&self, kind: RefusalRead) -> Option<RefusalCheck> {
        if matches!(
            self.phase(),
            JobPhase::Queued | JobPhase::Sending | JobPhase::Succeeded
        ) {
            return None;
        }
        let result = self.result()?;
        let attempt = self.attempts().last()?;
        let ended = attempt.ended_at()?;
        let account = attempt.account_evidence().map(|evidence| evidence.check());
        let earliest = match kind {
            RefusalRead::Account => match account? {
                SubmissionAccountCheck::Pending => {
                    return Some(RefusalCheck::pending_account(ended));
                }
                SubmissionAccountCheck::Completed(SubmissionPauseReason::KeyCheckUnavailable) => {
                    ended.checked_add(RECHECK_INTERVAL)?
                }
                SubmissionAccountCheck::NotRequired | SubmissionAccountCheck::Completed(_) => {
                    return None;
                }
            },
            RefusalRead::Receipt => {
                if self.phase() != JobPhase::Held
                    || !matches!(
                        result.final_result(),
                        SubmissionResult::NeedsOutcomeCheck { .. }
                    )
                    || account == Some(SubmissionAccountCheck::Pending)
                {
                    return None;
                }
                if account.is_some() {
                    ended
                } else {
                    ended.checked_add(RECHECK_INTERVAL)?
                }
            }
        };
        Some(RefusalCheck { kind, earliest })
    }
}
