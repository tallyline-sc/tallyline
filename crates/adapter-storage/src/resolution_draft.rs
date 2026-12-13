// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic explicit new-Draft creation from eligible immutable submission history.

use crate::api::SqliteReferenceCache;
use rusqlite::{Connection, TransactionBehavior};
use tallyline_reporting::api::model::{ManualAttachment, Report, ReportState};
use tallyline_shared_kernel::api::model::{ReportId, RowId, Timestamp};
use tallyline_submission::api::model::{JobId, JobPhase, SubmissionJob, SubmissionRepositoryError};
use tallyline_workflows::api::{
    ResolutionDraft, ResolutionDraftError, ResolutionDraftStore, WorkingCopyStore,
};

impl ResolutionDraftStore for SqliteReferenceCache {
    fn copy_attachment(
        &mut self,
        id: JobId,
        expected_revision: u64,
    ) -> Result<Option<ManualAttachment>, SubmissionRepositoryError> {
        let (_, report) = copy_source(&self.connection, id, expected_revision)?;
        Ok(report.attachment())
    }

    fn duplicate_resolved(
        &mut self,
        id: JobId,
        expected_revision: u64,
        at: Timestamp,
        copies: Option<&mut dyn WorkingCopyStore>,
    ) -> Result<ResolutionDraft, ResolutionDraftError> {
        self.copy_draft(id, expected_revision, None, at, copies)
    }

    fn duplicate_selected(
        &mut self,
        id: JobId,
        expected_revision: u64,
        rows: Vec<RowId>,
        at: Timestamp,
        copies: Option<&mut dyn WorkingCopyStore>,
    ) -> Result<ResolutionDraft, ResolutionDraftError> {
        self.copy_draft(id, expected_revision, Some(rows), at, copies)
    }
}

fn copy_source(
    connection: &Connection,
    id: JobId,
    expected_revision: u64,
) -> Result<(SubmissionJob, Report), SubmissionRepositoryError> {
    let (origin, released) =
        crate::queue::load_release(connection, id)?.ok_or(SubmissionRepositoryError::Invalid)?;
    if origin.revision() != expected_revision {
        return Err(SubmissionRepositoryError::Conflict);
    }
    if !origin.can_offer_copy() {
        return Err(SubmissionRepositoryError::Invalid);
    }
    let report = crate::queue::load_report(connection, released.id())?;
    if !matches!(
        (origin.phase(), report.state()),
        (JobPhase::Rejected, ReportState::Rejected)
            | (JobPhase::OutcomeUnknown, ReportState::OutcomeUnknown)
            | (
                JobPhase::PartiallyAccepted,
                ReportState::PartiallyAccepted | ReportState::Withdrawn
            )
    ) || report.release_binding() != released.release_binding()
        || report.attachment() != released.attachment()
        || report.key() != released.key()
        || report.game_version() != released.game_version()
        || report.observed_at() != released.observed_at()
        || report.faction_affinity() != released.faction_affinity()
        || report.rows() != released.rows()
    {
        return Err(SubmissionRepositoryError::Invalid);
    }
    Ok((origin, report))
}

impl SqliteReferenceCache {
    fn copy_draft(
        &mut self,
        id: JobId,
        expected_revision: u64,
        partial_rows: Option<Vec<RowId>>,
        at: Timestamp,
        copies: Option<&mut dyn WorkingCopyStore>,
    ) -> Result<ResolutionDraft, ResolutionDraftError> {
        use tallyline_submission::api::model::{SubmissionCommand, SubmissionResolutionAction};
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| SubmissionRepositoryError::Unavailable)?;
        let (origin, report) = copy_source(&transaction, id, expected_revision)?;
        let eligible = match partial_rows.as_deref() {
            Some(rows) => origin.can_copy_selection(rows),
            None => origin.can_duplicate_unknown() || origin.can_duplicate_rejected(),
        };
        if !eligible {
            return Err(SubmissionRepositoryError::Invalid.into());
        }
        if report.attachment().is_some() {
            copies
                .ok_or(ResolutionDraftError::AttachmentUnavailable)?
                .verify(&report)
                .map_err(|_| ResolutionDraftError::AttachmentUnavailable)?;
        }
        let changed = transaction
            .execute("INSERT INTO reports(version,payload) VALUES(0,'')", [])
            .map_err(|_| SubmissionRepositoryError::Unavailable)?;
        crate::queue::require_one(changed)?;
        let draft_id = transaction.last_insert_rowid();
        let identity = ReportId(
            draft_id
                .try_into()
                .map_err(|_| SubmissionRepositoryError::Invalid)?,
        );
        let draft = match &partial_rows {
            Some(rows) => report.duplicate_partial_rows_as_draft(identity, rows),
            None => report.duplicate_as_draft(identity),
        }
        .map_err(|_| SubmissionRepositoryError::Invalid)?;
        crate::queue::save_report(&transaction, &draft, 0)?;
        let changed = transaction
            .execute(
                "INSERT INTO report_recents(report_id,changed_order)
                 VALUES(?1,(SELECT COALESCE(MAX(changed_order),0)+1 FROM report_recents))",
                [draft_id],
            )
            .map_err(|_| SubmissionRepositoryError::Unavailable)?;
        crate::queue::require_one(changed)?;
        let action = match partial_rows {
            Some(rows) => SubmissionResolutionAction::SelectionDuplicated {
                source_revision: expected_revision,
                report: identity,
                rows,
                at,
            },
            None => SubmissionResolutionAction::Duplicated {
                report: identity,
                at,
            },
        };
        let change = origin
            .apply(SubmissionCommand::ResolveDelivery(action))
            .map_err(|_| SubmissionRepositoryError::Invalid)?;
        crate::queue::save_copy(&transaction, &change, identity)?;
        transaction
            .commit()
            .map_err(|_| SubmissionRepositoryError::Unavailable)?;
        Ok(ResolutionDraft {
            origin: change.into_state(),
            draft,
        })
    }
}
