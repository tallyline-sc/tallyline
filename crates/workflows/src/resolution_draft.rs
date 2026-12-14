// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit copying of eligible immutable origins into separate unreviewed Drafts.

use crate::api::WorkingCopyStore;
use tallyline_reporting::api::model::{ManualAttachment, Report};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};
use tallyline_submission::api::model::{JobId, SubmissionJob, SubmissionRepositoryError};

/// A failed copy publishes neither a Draft nor a change to the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolutionDraftError {
    /// The original job or the storage transaction was unavailable or inconsistent.
    Repository(SubmissionRepositoryError),
    /// The selected private region could not be verified.
    AttachmentUnavailable,
}

impl From<SubmissionRepositoryError> for ResolutionDraftError {
    fn from(error: SubmissionRepositoryError) -> Self {
        Self::Repository(error)
    }
}

/// The atomically committed origin annotation and separate unreviewed Draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionDraft {
    /// The retained immutable origin with its explicit copying link.
    pub origin: SubmissionJob,
    /// The separate new Draft requiring complete review and release.
    pub draft: Report,
}

/// Atomically creates a separate Draft from eligible immutable submission history.
/// Attached evidence requires a store and a verified private crop at copy time.
pub trait ResolutionDraftStore {
    /// Returns the private region required by an eligible copy, or `None` for text-only reports.
    ///
    /// # Errors
    /// Refuses stale, ineligible or inconsistent stored sources.
    fn copy_attachment(
        &mut self,
        id: JobId,
        expected_revision: u64,
    ) -> Result<Option<ManualAttachment>, SubmissionRepositoryError>;

    /// Copies an eligible whole-report origin at the displayed revision.
    ///
    /// # Errors
    /// Refuses stale, unresolved or already copied origins and empty eligible subsets.
    fn duplicate_resolved(
        &mut self,
        id: JobId,
        expected_revision: u64,
        at: Timestamp,
        copies: Option<&mut dyn WorkingCopyStore>,
    ) -> Result<ResolutionDraft, ResolutionDraftError>;

    /// Copies precisely the reviewed non-accepted rows in their original order.
    ///
    /// # Errors
    /// Refuses stale, unresolved or copied origins and empty, repeated or ineligible rows.
    fn duplicate_selected(
        &mut self,
        id: JobId,
        expected_revision: u64,
        rows: Vec<RowId>,
        at: Timestamp,
        copies: Option<&mut dyn WorkingCopyStore>,
    ) -> Result<ResolutionDraft, ResolutionDraftError>;
}
