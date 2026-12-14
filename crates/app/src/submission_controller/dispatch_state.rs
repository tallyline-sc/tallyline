// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sole reserved POST and active completion state, retained across persistence failures.

use super::SubmissionControlError;
use super::dispatch_preparation::{DispatchPreparation, PreparedDispatch};
use super::queue_state::QueueState;
use crate::api::{PendingSubmission, PendingSubmissionReservation, SubmissionSlot};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::ReleaseVersion;
use tallyline_submission::api::model::{
    JobId, ReleaseToken, SubmissionChange, SubmissionJob, SubmissionResult, SubmissionReturnReason,
};
use tallyline_submission::api::{CredentialApplication, SubmissionJobRepository};

enum ActiveSubmission {
    Waiting {
        sending: SubmissionJob,
        reply: PendingSubmission,
    },
    Ready(SubmissionChange),
}

enum PollMode {
    Running,
    Shutdown,
}

#[derive(Default)]
pub(super) struct DispatchState {
    reservation: Option<(JobId, PendingSubmissionReservation)>,
    active: Option<ActiveSubmission>,
    client_version: Option<ReleaseVersion>,
}
pub(super) enum DispatchProgress {
    Idle,
    Started,
    Scheduled,
}
impl DispatchState {
    pub(super) fn new(client_version: Option<ReleaseVersion>) -> Self {
        Self {
            client_version,
            ..Self::default()
        }
    }
    pub(super) fn is_active(&self) -> bool {
        self.active.is_some()
    }
    pub(super) fn release_reservation(&mut self) {
        self.reservation = None;
    }
    pub(super) fn cancel_reservation(&mut self, id: JobId) {
        if self
            .reservation
            .as_ref()
            .is_some_and(|(reserved, _)| *reserved == id)
        {
            self.release_reservation();
        }
    }
    pub(super) fn advance(
        &mut self,
        mut context: DispatchPreparation<'_>,
        credentials: &CredentialApplication,
        token: Option<&ReleaseToken>,
    ) -> Result<DispatchProgress, SubmissionControlError> {
        if let Some((id, mut reservation)) = self.reservation.take() {
            let slot = match reservation.poll_slot() {
                Ok(Some(slot)) => slot,
                Ok(None) => {
                    self.reservation = Some((id, reservation));
                    return Ok(DispatchProgress::Idle);
                }
                Err(_) => return Err(SubmissionControlError::Unavailable),
            };
            let Some(prepared) = context.prepare_reserved(id, credentials, token)? else {
                return Ok(DispatchProgress::Idle);
            };
            self.dispatch_prepared(&mut context, prepared, slot, token)?;
            return Ok(DispatchProgress::Started);
        }
        self.reservation = context.reserve_candidate(credentials, token)?;
        Ok(DispatchProgress::Scheduled)
    }
    fn dispatch_prepared(
        &mut self,
        context: &mut DispatchPreparation<'_>,
        work: PreparedDispatch<'_>,
        slot: SubmissionSlot,
        token: Option<&ReleaseToken>,
    ) -> Result<(), SubmissionControlError> {
        let sending = context.begin_attempt(&work)?;
        match context.dispatch_if_current(work, slot.bind_origin(&sending), token) {
            Ok(Some(reply)) => {
                self.active = Some(ActiveSubmission::Waiting { sending, reply });
                Ok(())
            }
            outcome => {
                let change = sending
                    .complete_dispatch(
                        SubmissionResult::Returned(SubmissionReturnReason::PreflightChanged),
                        context.now(),
                        &[],
                        self.client_version,
                    )
                    .map_err(|_| SubmissionControlError::Invalid)?;
                self.active = Some(ActiveSubmission::Ready(change));
                outcome.map(|_| ())
            }
        }
    }
    pub(super) fn commit_completion(
        &mut self,
        store: &mut SqliteReferenceCache,
        clock: &dyn Clock,
        queue: &mut QueueState,
    ) -> Result<Option<SubmissionJob>, SubmissionControlError> {
        self.poll_completion(store, clock, queue, PollMode::Running)
    }

    fn poll_completion(
        &mut self,
        store: &mut SqliteReferenceCache,
        clock: &dyn Clock,
        queue: &mut QueueState,
        mode: PollMode,
    ) -> Result<Option<SubmissionJob>, SubmissionControlError> {
        let Some(active) = self.active.take() else {
            return Ok(None);
        };
        let change = match active {
            ActiveSubmission::Ready(change) => change,
            ActiveSubmission::Waiting { sending, mut reply } => {
                let result = match reply.poll_result() {
                    Some(result) => result,
                    None if matches!(mode, PollMode::Shutdown) => SubmissionResult::Unknown,
                    None => {
                        self.active = Some(ActiveSubmission::Waiting { sending, reply });
                        return Ok(None);
                    }
                };
                sending
                    .complete_dispatch(result, clock.now(), queue.jobs(), self.client_version)
                    .map_err(|_| SubmissionControlError::Invalid)?
            }
        };
        if let Err(error) = SubmissionJobRepository::save(store, &change) {
            self.active = Some(ActiveSubmission::Ready(change));
            return Err(SubmissionControlError::Repository(error));
        }
        let committed = change.into_state();
        super::failure_diagnostics::record(&committed);
        queue.update(committed.clone());
        Ok(Some(committed))
    }
    pub(super) fn shutdown(
        &mut self,
        store: &mut SqliteReferenceCache,
        clock: &dyn Clock,
        queue: &mut QueueState,
    ) -> Result<(), SubmissionControlError> {
        self.release_reservation();
        self.poll_completion(store, clock, queue, PollMode::Shutdown)?;
        Ok(())
    }
}
