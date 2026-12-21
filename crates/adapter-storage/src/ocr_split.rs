// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transactional reassignment of existing page records to two checked headers.

use super::{failure, preparation, publish, unavailable, update};
use crate::ocr_header::Header;
use crate::ocr_read;
use rusqlite::Transaction;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_workflows::api::model::{OcrDraft, OcrDraftError, OcrPart};

pub(super) fn apply(
    tx: &Transaction<'_>,
    shown: &OcrDraft,
    parts: [OcrPart; 2],
    clock: &impl Clock,
) -> Result<ReportId, OcrDraftError> {
    let current = ocr_read::read(tx, shown.id)
        .map_err(failure)?
        .ok_or(OcrDraftError::Conflict)?;
    let now = clock.now();
    current.check_split(shown, now)?;
    let report = i64::try_from(current.id.0).map_err(|_| OcrDraftError::Invalid)?;
    let header = ocr_read::checked_header(tx, current.id).map_err(failure)?;
    let expected = revision(&header.value)?;
    let [first, mut second] = header.value.split(parts).map_err(failure)?;
    let digest = update::replace_header(
        tx,
        report,
        expected,
        header.binding,
        revision(&first)?,
        &first.encode().map_err(failure)?,
    )?;
    let later = revision(&second)?;
    make_room(tx, report, current.pages.len(), current.pages.len())?;
    move_pages(tx, &first, report, report, report)?;
    let added = preparation::insert_header(tx, later, &second.at(now).map_err(failure)?)?;
    move_pages(tx, &second, report, report, added)?;
    ocr_read::read(tx, current.id)
        .map_err(failure)?
        .filter(|saved| saved.review.binding == digest)
        .ok_or(OcrDraftError::Invalid)?;
    publish(tx, added)
}

pub(super) fn revision(header: &Header) -> Result<i64, OcrDraftError> {
    header
        .revision()
        .try_into()
        .map_err(|_| OcrDraftError::Invalid)
}

pub(super) fn make_room(
    tx: &Transaction<'_>,
    report: i64,
    expected: usize,
    total: usize,
) -> Result<(), OcrDraftError> {
    let offset = i64::try_from(total).map_err(|_| OcrDraftError::Invalid)?;
    let count = tx
        .execute(
            "UPDATE ocr_pages SET ordinal=ordinal+?1 WHERE report_id=?2",
            (offset, report),
        )
        .map_err(unavailable)?;
    if count != expected {
        return Err(OcrDraftError::Conflict);
    }
    Ok(())
}

pub(super) fn move_pages(
    tx: &Transaction<'_>,
    header: &Header,
    from: i64,
    other: i64,
    to: i64,
) -> Result<(), OcrDraftError> {
    let mut statement = tx
        .prepare(
            "UPDATE ocr_pages SET report_id=?1,ordinal=?2 WHERE report_id IN (?3,?4) AND capture_sha256=?5",
        )
        .map_err(unavailable)?;
    for (index, page) in header.pages().iter().enumerate() {
        let ordinal = i64::try_from(index).map_err(|_| OcrDraftError::Invalid)?;
        if statement
            .execute((to, ordinal, from, other, page.capture))
            .map_err(unavailable)?
            != 1
        {
            return Err(OcrDraftError::Conflict);
        }
    }
    Ok(())
}
