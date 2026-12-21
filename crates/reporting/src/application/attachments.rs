// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Save-before-publish attachment decisions.

use super::ReportingApplication;
use crate::api::model::{AttachmentBinding, AttachmentRegion, ImageHash, Report, ReportId};
use crate::api::{AttachmentEdit, ReportRepository, RepositoryError};
use tallyline_shared_kernel::api::Clock;

impl<R: ReportRepository, C: Clock> ReportingApplication<R, C> {
    /// Loads the current Draft for version-bound cross-context attachment work.
    ///
    /// # Errors
    /// Returns invalid or unavailable persistent state.
    pub fn draft(&mut self, id: ReportId) -> Result<Option<Report>, RepositoryError> {
        self.repository.load_draft(id)
    }
    /// Commits privacy confirmation and the already stored private-crop digest in one repository save.
    ///
    /// # Errors
    /// Refuses stale Report versions, changed bindings and failed persistence without publishing a result.
    pub fn confirm_attachment_copy(
        &mut self,
        id: ReportId,
        expected: u64,
        binding: AttachmentBinding,
        digest: ImageHash,
    ) -> Result<Report, RepositoryError> {
        self.save_copy(id, expected, binding, None, digest)
    }

    /// Replaces a selected parent with its explicitly approved subregion in one save.
    ///
    /// # Errors
    /// Refuses a stale parent, an invalid crop or an unsuccessful save.
    pub fn confirm_attachment_crop(
        &mut self,
        id: ReportId,
        expected: u64,
        parent: AttachmentBinding,
        local: AttachmentRegion,
        digest: ImageHash,
    ) -> Result<Report, RepositoryError> {
        self.save_copy(id, expected, parent, Some(local), digest)
    }

    fn save_copy(
        &mut self,
        id: ReportId,
        expected: u64,
        parent: AttachmentBinding,
        local: Option<AttachmentRegion>,
        digest: ImageHash,
    ) -> Result<Report, RepositoryError> {
        let mut report = self
            .repository
            .load_draft(id)?
            .ok_or(RepositoryError::Invalid)?;
        if report.version() != expected {
            return Err(RepositoryError::Conflict);
        }
        let attachment = report
            .attachment()
            .filter(|value| value.binding() == parent)
            .ok_or(RepositoryError::Invalid)?;
        let binding = if let Some(local) = local {
            let child = parent
                .cropped(local)
                .map_err(|_| RepositoryError::Invalid)?;
            report
                .edit_attachment(AttachmentEdit::Select(child, attachment.time()))
                .map_err(|_| RepositoryError::Invalid)?;
            child
        } else {
            parent
        };
        report
            .edit_attachment(AttachmentEdit::ConfirmPreview(binding))
            .map_err(|_| RepositoryError::Invalid)?;
        report
            .edit_attachment(AttachmentEdit::BindWorkingCopy(binding, digest))
            .map_err(|_| RepositoryError::Invalid)?;
        self.repository.save_draft(&report, expected)?;
        Ok(report)
    }
    /// Persists one value-bound attachment decision before publishing the changed Draft.
    ///
    /// # Errors
    /// Returns stale edits, invalid privacy/time decisions or unavailable storage.
    pub fn edit_attachment(
        &mut self,
        id: ReportId,
        expected: u64,
        edit: AttachmentEdit,
    ) -> Result<Report, RepositoryError> {
        let mut report = self
            .repository
            .load_draft(id)?
            .ok_or(RepositoryError::Invalid)?;
        if report.version() != expected {
            return Err(RepositoryError::Conflict);
        }
        report
            .edit_attachment(edit)
            .map_err(|_| RepositoryError::Invalid)?;
        if report.version() > expected {
            self.repository.save_draft(&report, expected)?;
        }
        Ok(report)
    }
}
