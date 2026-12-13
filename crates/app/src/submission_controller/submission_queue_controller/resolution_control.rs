// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact-version explicit resolution commands without submission authority.

use super::SubmissionQueueController;
use crate::api::SubmissionControlError;
use tallyline_shared_kernel::api::model::RowId;
use tallyline_submission::api::model::{
    JobId, JobPhase, ReceiptDecision, ReleaseToken, SubmissionCommand, SubmissionJob,
    SubmissionResolutionAction,
};
use tallyline_submission::api::{CredentialApplication, SubmissionJobRepository};
use tallyline_workflows::api::{
    ResolutionDraft, ResolutionDraftError, ResolutionDraftStore as _, WorkingCopyStore,
};

impl SubmissionQueueController {
    pub(crate) fn refresh_copy_sources(
        &mut self,
        now: tallyline_shared_kernel::api::model::Timestamp,
    ) -> bool {
        self.queue
            .copy_sources
            .refresh(&mut self.store, self.copies.as_ref(), now)
    }

    pub(crate) fn copy_sources(&self) -> &std::collections::BTreeMap<JobId, u64> {
        self.queue.copy_sources.available()
    }

    /// Records an explicit received or not-received statement for the displayed unknown origin.
    ///
    /// # Errors
    /// Refuses stale revisions, ineligible phases and failed local persistence.
    pub fn decide_unknown(
        &mut self,
        id: JobId,
        expected: u64,
        decision: ReceiptDecision,
    ) -> Result<SubmissionJob, SubmissionControlError> {
        self.apply_resolution(
            id,
            expected,
            SubmissionResolutionAction::Decision {
                decision,
                at: self.clock.now(),
            },
        )
    }

    /// Creates a separate unreviewed Draft from an eligible immutable origin.
    ///
    /// # Errors
    /// Refuses stale or ineligible origins and failed atomic persistence.
    pub fn duplicate_resolved(
        &mut self,
        id: JobId,
        expected: u64,
    ) -> Result<ResolutionDraft, SubmissionControlError> {
        let result = self.store.duplicate_resolved(
            id,
            expected,
            self.clock.now(),
            self.copies
                .as_mut()
                .map(|store| store as &mut dyn WorkingCopyStore),
        );
        self.publish_copy(id, result)
    }

    /// Copies the chosen non-accepted rows of the displayed partial submission.
    ///
    /// # Errors
    /// Refuses stale revisions, invalid selections and failed atomic persistence.
    pub fn duplicate_selected(
        &mut self,
        id: JobId,
        expected: u64,
        rows: Vec<RowId>,
    ) -> Result<ResolutionDraft, SubmissionControlError> {
        let result = self.store.duplicate_selected(
            id,
            expected,
            rows,
            self.clock.now(),
            self.copies
                .as_mut()
                .map(|store| store as &mut dyn WorkingCopyStore),
        );
        self.publish_copy(id, result)
    }

    fn publish_copy(
        &mut self,
        id: JobId,
        result: Result<ResolutionDraft, ResolutionDraftError>,
    ) -> Result<ResolutionDraft, SubmissionControlError> {
        let duplicated = result.map_err(|error| match error {
            ResolutionDraftError::Repository(error) => {
                if error == tallyline_submission::api::model::SubmissionRepositoryError::Invalid {
                    self.queue.copy_sources.invalidate(id);
                }
                SubmissionControlError::Repository(error)
            }
            ResolutionDraftError::AttachmentUnavailable => {
                self.queue.copy_sources.invalidate(id);
                SubmissionControlError::AttachmentUnavailable
            }
        })?;
        self.queue.update(duplicated.origin.clone());
        Ok(duplicated)
    }

    fn resolution_job(
        &mut self,
        id: JobId,
        expected: u64,
    ) -> Result<SubmissionJob, SubmissionControlError> {
        let job = SubmissionJobRepository::load(&mut self.store, id)
            .map_err(SubmissionControlError::Repository)?
            .ok_or(SubmissionControlError::Invalid)?;
        if job.revision() != expected {
            return Err(SubmissionControlError::Conflict);
        }
        if !matches!(
            job.phase(),
            JobPhase::OutcomeUnknown | JobPhase::PartiallyAccepted
        ) {
            return Err(SubmissionControlError::Invalid);
        }
        Ok(job)
    }
}

impl SubmissionQueueController {
    /// Starts a bounded read-only check for the exact displayed partial or unknown origin.
    ///
    /// # Errors
    /// Refuses stale origins, missing current account validation and occupied read work.
    pub fn check_receipts(
        &mut self,
        id: JobId,
        expected: u64,
        credentials: &CredentialApplication,
        token: Option<&ReleaseToken>,
    ) -> Result<(), SubmissionControlError> {
        let job = self.resolution_job(id, expected)?;
        if !job.can_check_receipts() {
            return Err(SubmissionControlError::Invalid);
        }
        self.row_receipts
            .begin(&self.client, job, credentials, token)
    }
}

impl SubmissionQueueController {
    /// Records a version-bound statement for one unresolved partial row.
    ///
    /// # Errors
    /// Refuses stale, resolved or foreign rows and failed atomic persistence.
    pub fn decide_row(
        &mut self,
        id: JobId,
        expected: u64,
        row: RowId,
        decision: ReceiptDecision,
    ) -> Result<SubmissionJob, SubmissionControlError> {
        self.apply_resolution(
            id,
            expected,
            SubmissionResolutionAction::RowDecision {
                row,
                decision,
                at: self.clock.now(),
            },
        )
    }
    fn apply_resolution(
        &mut self,
        id: JobId,
        expected: u64,
        action: SubmissionResolutionAction,
    ) -> Result<SubmissionJob, SubmissionControlError> {
        let job = self.resolution_job(id, expected)?;
        let change = job
            .apply(SubmissionCommand::ResolveDelivery(action))
            .map_err(SubmissionControlError::Refused)?;
        SubmissionJobRepository::save(&mut self.store, &change)
            .map_err(SubmissionControlError::Repository)?;
        let committed = change.into_state();
        self.queue.update(committed.clone());
        Ok(committed)
    }
}
