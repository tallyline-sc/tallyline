// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optimistic updates to one saved OCR report in the caller's write transaction.

use super::{failure, unavailable};
use crate::{ocr_header, ocr_read, reports};
use rusqlite::Transaction;
use tallyline_shared_kernel::api::Clock;
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, OcrDraftError};

pub(super) fn apply(
    tx: &Transaction<'_>,
    shown: &OcrDraft,
    decision: OcrDecision<'_>,
    clock: &impl Clock,
) -> Result<OcrDraft, OcrDraftError> {
    let report = i64::try_from(shown.id.0).map_err(|_| OcrDraftError::Invalid)?;
    let mut current = ocr_read::read(tx, shown.id)
        .map_err(failure)?
        .ok_or(OcrDraftError::Conflict)?;
    if let OcrDecision::ConfirmPrice { snapshot, .. }
    | OcrDecision::SetStatus { snapshot, .. }
    | OcrDecision::ConfirmStatus { snapshot, .. }
    | OcrDecision::ConfirmStock { snapshot, .. } = decision
    {
        use tallyline_submission::api::model::SubmissionRepositoryError;
        crate::reference_consistency::check(tx, snapshot).map_err(|error| match error {
            SubmissionRepositoryError::Conflict => OcrDraftError::Conflict,
            SubmissionRepositoryError::Invalid => OcrDraftError::Invalid,
            SubmissionRepositoryError::Unavailable => OcrDraftError::Unavailable,
        })?;
    }
    let expected = i64::try_from(current.review.revision).map_err(|_| OcrDraftError::Invalid)?;
    let previous = current.review.binding;
    current.decide(shown, decision, clock.now(), || {
        super::preparation::versions(tx).map_err(failure)
    })?;
    let revision = i64::try_from(current.review.revision).map_err(|_| OcrDraftError::Invalid)?;
    let header = ocr_read::checked_header(tx, shown.id).map_err(failure)?;
    let payload = header
        .value
        .reviewed(&current.choices, current.review)
        .map_err(failure)?;
    let digest = replace_header(tx, report, expected, previous, revision, &payload)?;
    ocr_read::read(tx, shown.id)
        .map_err(failure)?
        .filter(|saved| saved.review.binding == digest && saved.choices == current.choices)
        .ok_or(OcrDraftError::Invalid)
}

pub(super) fn replace_header(
    tx: &Transaction<'_>,
    report: i64,
    expected: i64,
    previous: [u8; 32],
    revision: i64,
    payload: &str,
) -> Result<[u8; 32], OcrDraftError> {
    if payload.len() > ocr_read::MAX_DOCUMENT {
        return Err(OcrDraftError::Invalid);
    }
    let digest = ocr_header::binding(report, payload);
    let changed = tx
        .execute(
            "UPDATE reports SET version=?1,payload=?2,ocr_sha256=?3
             WHERE id=?4 AND version=?5 AND kind='ocr' AND phase='draft' AND ocr_sha256=?6",
            (revision, payload, digest, report, expected, previous),
        )
        .map_err(unavailable)?;
    if changed != 1 {
        return Err(OcrDraftError::Conflict);
    }
    reports::touch_recent(tx, report).map_err(unavailable)?;
    Ok(digest)
}
