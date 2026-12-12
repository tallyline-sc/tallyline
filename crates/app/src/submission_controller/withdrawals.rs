// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One explicit row mutation retains sealed completion through every local save failure.

use super::SubmissionControlError;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::ReleaseVersion;
use tallyline_submission::api::model::{
    CompletedWithdrawal, JobId, SubmissionLifecycle, SubmissionRepositoryError,
    SubmissionWithdrawal, WithdrawalClaim, WithdrawalFailure, WithdrawalResponse,
};
use tallyline_workflows::api::{SubmissionLifecycleStore, SubmissionWithdrawalStore};
use tokio::sync::oneshot::{Receiver, error::TryRecvError};

enum Work {
    Reading {
        claim: WithdrawalClaim,
        receiver: Receiver<Result<WithdrawalResponse, WithdrawalFailure>>,
    },
    Saving(CompletedWithdrawal),
}
#[derive(Default)]
pub(super) struct Withdrawals {
    work: Option<Work>,
    failure: Option<SubmissionControlError>,
}
impl Withdrawals {
    pub(super) fn busy(&self) -> bool {
        self.work.is_some()
    }
    pub(super) const fn failure(&self) -> Option<&SubmissionControlError> {
        self.failure.as_ref()
    }
    pub(super) fn begin(
        &mut self,
        claim: WithdrawalClaim,
        receiver: Receiver<Result<WithdrawalResponse, WithdrawalFailure>>,
    ) {
        self.work = Some(Work::Reading { claim, receiver });
        self.failure = None;
    }
    pub(super) fn undispatched(&mut self, claim: WithdrawalClaim, clock: &dyn Clock) {
        self.work = Some(Work::Saving(
            WithdrawalResponse::failed(claim, WithdrawalFailure::Unavailable).complete(clock),
        ));
    }
    pub(super) fn seal(&mut self, clock: &dyn Clock, version: Option<ReleaseVersion>) {
        self.work = match self.work.take() {
            Some(Work::Reading {
                claim,
                mut receiver,
            }) => {
                let response = match receiver.try_recv() {
                    Ok(Ok(response)) if response.claim() == &claim => response,
                    Ok(Ok(_)) => {
                        WithdrawalResponse::failed(claim, WithdrawalFailure::InvalidResponse)
                    }
                    Ok(Err(failure)) => WithdrawalResponse::failed(claim, failure),
                    Err(TryRecvError::Closed) => {
                        WithdrawalResponse::failed(claim, WithdrawalFailure::Uncertain)
                    }
                    Err(TryRecvError::Empty) => {
                        self.work = Some(Work::Reading { claim, receiver });
                        return;
                    }
                };
                Some(Work::Saving(response.complete_for_release(clock, version)))
            }
            retained => retained,
        };
    }

    pub(super) fn save(
        &mut self,
        store: &mut SqliteReferenceCache,
    ) -> Option<(JobId, SubmissionWithdrawal, SubmissionLifecycle)> {
        let Some(Work::Saving(completed)) = &self.work else {
            return None;
        };
        let job = completed.claim().job();
        let saved = store.commit_withdrawal(completed).and_then(|ledger| {
            let lifecycle = store
                .load_lifecycle(job)?
                .ok_or(SubmissionRepositoryError::Invalid)?;
            Ok((job, ledger, lifecycle))
        });
        match saved {
            Ok(update) => {
                self.work = None;
                self.failure = None;
                Some(update)
            }
            Err(error) => {
                self.failure = Some(SubmissionControlError::Repository(error));
                None
            }
        }
    }
}
