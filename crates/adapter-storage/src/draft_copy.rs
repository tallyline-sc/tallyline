// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validates immutable copy provenance independently of subsequent Draft edits.

use crate::api::StorageError;
use crate::resolution_action_document::ResolutionActionDocument;
use rusqlite::{Connection, Row};
use sha2::{Digest, Sha256};
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_submission::api::model::{
    JobId, SubmissionJob, SubmissionRepositoryError, SubmissionResolutionAction,
};

#[derive(PartialEq, Eq)]
pub(crate) struct Binding {
    draft: i64,
    revision: i64,
    digest: String,
}

fn integer(value: u64) -> Result<i64, SubmissionRepositoryError> {
    i64::try_from(value).map_err(|_| SubmissionRepositoryError::Invalid)
}

fn hex_digest(bytes: &[u8]) -> Result<String, SubmissionRepositoryError> {
    use std::fmt::Write as _;
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(hex, "{byte:02x}").map_err(|_| SubmissionRepositoryError::Invalid)?;
    }
    Ok(hex)
}

fn selection(job: &SubmissionJob) -> Result<Option<Binding>, SubmissionRepositoryError> {
    for action in job.resolution_actions() {
        if let SubmissionResolutionAction::SelectionDuplicated {
            report,
            source_revision,
            ..
        } = action
        {
            let input = (
                "tallyline.draft-selection.v1",
                crate::lifecycle_binding::hash(job)?,
                ResolutionActionDocument::from(action),
            );
            let bytes =
                serde_json::to_vec(&input).map_err(|_| SubmissionRepositoryError::Invalid)?;
            return Ok(Some(Binding {
                draft: self::integer(report.0)?,
                revision: self::integer(*source_revision)?,
                digest: self::hex_digest(&bytes)?,
            }));
        }
    }
    Ok(None)
}

pub(crate) fn read(row: &Row<'_>) -> rusqlite::Result<Option<Binding>> {
    let Some(_) = row.get::<_, Option<i64>>("draft_report")? else {
        return Ok(None);
    };
    Ok(Some(Binding {
        draft: row.get::<_, i64>("target")?,
        revision: row.get("source_revision")?,
        digest: row.get("binding")?,
    }))
}

pub(crate) fn verify(
    stored: Option<Binding>,
    job: &SubmissionJob,
) -> Result<(), SubmissionRepositoryError> {
    if stored != self::selection(job)? {
        return Err(SubmissionRepositoryError::Invalid);
    }
    Ok(())
}

pub(crate) fn verify_history(connection: &Connection) -> Result<(), StorageError> {
    let mut statement = connection.prepare(
        "SELECT id FROM submission_jobs WHERE phase='partially_accepted'
         UNION SELECT source_job FROM submission_draft_copies",
    )?;
    let ids = statement.query_map([], |row| row.get::<_, i64>(0))?;
    for id in ids {
        crate::queue::load_job(
            connection,
            JobId(u64::try_from(id?).map_err(|_| StorageError::InvalidCache)?),
        )
        .map_err(|_| StorageError::InvalidCache)?
        .ok_or(StorageError::InvalidCache)?;
    }
    Ok(())
}

pub(crate) fn record(
    connection: &Connection,
    current: &SubmissionJob,
    next: &SubmissionJob,
    draft: Option<ReportId>,
) -> Result<(), SubmissionRepositoryError> {
    let added = next
        .resolution_actions()
        .strip_prefix(current.resolution_actions())
        .ok_or(SubmissionRepositoryError::Invalid)?;
    match (added, draft) {
        ([SubmissionResolutionAction::SelectionDuplicated { report, .. }], Some(id))
            if *report == id =>
        {
            let proof = self::selection(next)?.ok_or(SubmissionRepositoryError::Invalid)?;
            let changed = connection.execute(
                "INSERT INTO submission_draft_copies(source_job,draft_report,source_revision,binding)
                 VALUES(?1,?2,?3,?4)",
                (self::integer(next.id().0)?, proof.draft, proof.revision, proof.digest),
            ).map_err(|_| SubmissionRepositoryError::Unavailable)?;
            crate::queue::require_one(changed)
        }
        ([SubmissionResolutionAction::Duplicated { report, .. }], Some(id)) if *report == id => {
            Ok(())
        }
        ([], None)
        | (
            [
                SubmissionResolutionAction::RowDecision { .. }
                | SubmissionResolutionAction::Decision { .. }
                | SubmissionResolutionAction::Verified { .. },
            ],
            None,
        ) => Ok(()),
        _ => Err(SubmissionRepositoryError::Invalid),
    }
}
