// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One atomic reassignment of all source pages to the surviving OCR report.

use super::{failure, split, unavailable, update};
use crate::ocr_header::Header;
use crate::ocr_read::{self, CheckedHeader};
use rusqlite::Transaction;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_workflows::api::model::{OcrDraftError, OcrMergePlan, OcrPart};

pub(super) fn apply(
    tx: &Transaction<'_>,
    plan: &OcrMergePlan,
    part: OcrPart,
    clock: &impl Clock,
) -> Result<(), OcrDraftError> {
    let pair = plan.pair();
    let load = |id| {
        ocr_read::read(tx, id)
            .map_err(failure)?
            .ok_or(OcrDraftError::Conflict)
    };
    let current = load(pair.current())?;
    let other = load(pair.other())?;
    plan.check(&current, &other, clock.now())?;
    let left = ocr_read::checked_header(tx, current.id).map_err(failure)?;
    let right = ocr_read::checked_header(tx, other.id).map_err(failure)?;
    let report = i64::try_from(current.id.0).map_err(|_| OcrDraftError::Invalid)?;
    let retired = i64::try_from(other.id.0).map_err(|_| OcrDraftError::Invalid)?;
    let partner = split::revision(&right.value)?;
    let digest = replace(tx, left, right.value, part, report, retired)?;
    let recent = tx
        .execute("DELETE FROM report_recents WHERE report_id=?1", [retired])
        .map_err(unavailable)?;
    let removed = tx
        .execute(
            "DELETE FROM reports WHERE id=?1 AND version=?2 AND kind='ocr'
         AND phase='draft' AND ocr_sha256=?3",
            (retired, partner, right.binding),
        )
        .map_err(unavailable)?;
    if recent != 1 || removed != 1 {
        return Err(OcrDraftError::Conflict);
    }
    verify(tx, current.id, digest, pair.pages())
}

pub(super) fn replace(
    tx: &Transaction<'_>,
    left: CheckedHeader,
    right: Header,
    part: OcrPart,
    report: i64,
    source: i64,
) -> Result<[u8; 32], OcrDraftError> {
    let resident = if report == source {
        part.pages.len()
    } else {
        left.value.pages().len()
    };
    let expected = split::revision(&left.value)?;
    let header = left.value.merge(right, part).map_err(failure)?;
    let digest = update::replace_header(
        tx,
        report,
        expected,
        left.binding,
        split::revision(&header)?,
        &header.encode().map_err(failure)?,
    )?;
    split::make_room(tx, report, resident, header.pages().len())?;
    split::move_pages(tx, &header, report, source, report)?;
    Ok(digest)
}

pub(super) fn verify(
    tx: &Transaction<'_>,
    id: ReportId,
    digest: [u8; 32],
    total: usize,
) -> Result<(), OcrDraftError> {
    let saved = ocr_read::read(tx, id)
        .map_err(failure)?
        .ok_or(OcrDraftError::Conflict)?;
    if saved.review.binding != digest || saved.pages.len() != total {
        return Err(OcrDraftError::Invalid);
    }
    Ok(())
}
