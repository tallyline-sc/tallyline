// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review and transfer of a queue worksheet into one matching open report.

use super::preparation::Prepared;
use super::{OcrGrouping, checked_preparation, failure, merge};
use crate::ocr_read;
use rusqlite::Transaction;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_workflows::api::model::{
    IncomingPages, OcrDraft, OcrDraftError, OcrPart, StagedEvidence,
};

pub(super) fn checked(
    tx: &Transaction<'_>,
    staged: &StagedEvidence<'_>,
    grouping: &OcrGrouping,
    target: ReportId,
) -> Result<(OcrDraft, Prepared), OcrDraftError> {
    if !grouping.reports.contains_key(&target) {
        return Err(OcrDraftError::Grouping);
    }
    let prepared = checked_preparation(tx, staged, Some(grouping))?;
    let current = ocr_read::read(tx, target)
        .map_err(failure)?
        .ok_or(OcrDraftError::Conflict)?;
    if current.pages.len() + staged.pages().len() > ocr_read::MAX_PAGES {
        return Err(OcrDraftError::Invalid);
    }
    Ok((current, prepared))
}

pub(super) fn sources(
    tx: &Transaction<'_>,
    staged: &StagedEvidence<'_>,
    grouping: &OcrGrouping,
    target: ReportId,
) -> Result<(OcrDraft, OcrDraft<IncomingPages>), OcrDraftError> {
    let (current, prepared) = checked(tx, staged, grouping, target)?;
    Ok((current, prepared.worksheet(grouping.incoming)?))
}

pub(super) fn apply(
    tx: &Transaction<'_>,
    current: &OcrDraft,
    prepared: Prepared,
    part: OcrPart,
) -> Result<(), OcrDraftError> {
    let report = i64::try_from(current.id.0).map_err(|_| OcrDraftError::Invalid)?;
    let left = ocr_read::checked_header(tx, current.id).map_err(failure)?;
    let incoming = prepared.transfer(tx, report, current.pages.len())?;
    let total = part.pages.len();
    let digest = merge::replace(tx, left, incoming, part, report, report)?;
    merge::verify(tx, current.id, digest, total)
}
