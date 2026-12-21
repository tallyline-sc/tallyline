// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Key-only reads on durable removal holds, with save-only retries.

use super::SubmissionControlError;
use super::queue_state::QueueState;
use crate::api::HttpClient;
use crate::api::model::HttpAdmissionFailure;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::Clock;
use tallyline_submission::api::model::{
    SubmissionPauseReason, SubmissionRepositoryError, SubmissionServiceFence,
    WithdrawalAccountCheck, WithdrawalRecovery,
};
use tallyline_submission::api::{CredentialApplication, ValidationIdentity};
use tallyline_workflows::api::SubmissionWithdrawalStore;
use tokio::sync::oneshot::Receiver;
use tokio::sync::oneshot::error::TryRecvError;

enum Work {
    Reading {
        fence: SubmissionServiceFence,
        validation: ValidationIdentity,
        receiver: Receiver<SubmissionPauseReason>,
    },
    Saving {
        fence: SubmissionServiceFence,
        check: WithdrawalAccountCheck,
    },
}

#[derive(Default)]
pub(super) struct WithdrawalAccountRecovery {
    work: Option<Work>,
}

impl WithdrawalAccountRecovery {
    pub(super) fn advance(
        &mut self,
        store: &mut SqliteReferenceCache,
        client: &HttpClient,
        queue: &mut QueueState,
        clock: &dyn Clock,
        credentials: &CredentialApplication,
    ) -> Result<bool, SubmissionControlError> {
        if let Some(Work::Reading {
            fence,
            validation,
            receiver,
        }) = &mut self.work
        {
            let at = clock.now();
            let check = match receiver.try_recv() {
                Ok(SubmissionPauseReason::KeyChecked) => WithdrawalAccountCheck::Verified(at),
                Ok(SubmissionPauseReason::Reauthenticate) => WithdrawalAccountCheck::Rejected(at),
                Err(TryRecvError::Empty) => return Ok(false),
                Ok(
                    SubmissionPauseReason::KeyCheckUnavailable
                    | SubmissionPauseReason::AppToken
                    | SubmissionPauseReason::UpdateRequired,
                )
                | Err(TryRecvError::Closed) => WithdrawalAccountCheck::Unavailable(at),
            };
            if credentials.active_validation() != Some(validation) {
                self.work = None;
                return Ok(false);
            }
            self.work = Some(Work::Saving {
                fence: *fence,
                check,
            });
        }
        if self.work.is_some() {
            return self.save(store, queue);
        }
        let Some(validation) = credentials.active_validation() else {
            return Ok(false);
        };
        let now = clock.now();
        for ledger in queue.withdrawals().values() {
            let Some(fence) = ledger.account_check_due(now) else {
                continue;
            };
            let operation = ledger
                .held_operation(fence)
                .ok_or(SubmissionControlError::Invalid)?;
            let account = &operation.claim().request().header().account;
            let Some(values) = credentials.credentials_for(account) else {
                continue;
            };
            let receiver = match client.begin_account_recheck(values, account) {
                Ok(receiver) => receiver,
                Err(HttpAdmissionFailure::Busy) => break,
                Err(HttpAdmissionFailure::Stopped) => {
                    return Err(SubmissionControlError::Unavailable);
                }
                Err(HttpAdmissionFailure::InvalidJob) => {
                    return Err(SubmissionControlError::Invalid);
                }
            };
            self.work = Some(Work::Reading {
                fence,
                validation: validation.clone(),
                receiver,
            });
            break;
        }
        Ok(false)
    }

    pub(super) fn save(
        &mut self,
        store: &mut SqliteReferenceCache,
        queue: &mut QueueState,
    ) -> Result<bool, SubmissionControlError> {
        let Some(Work::Saving { fence, check }) = self.work else {
            return Ok(false);
        };
        match store.recover_withdrawal(fence, WithdrawalRecovery::Check(check)) {
            Ok(ledger) => {
                self.work = None;
                queue.record_withdrawal(fence.source(), ledger);
                Ok(true)
            }
            Err(error) => {
                if error != SubmissionRepositoryError::Unavailable {
                    self.work = None;
                }
                Err(SubmissionControlError::Repository(error))
            }
        }
    }
}
