// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads one bounded and internally consistent snapshot without opening any screenshot.

use crate::api::StorageError;
use crate::ocr_header::{self, Header, PageBinding};
use crate::ocr_page;
use rusqlite::{Connection, OptionalExtension};
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::{CaptureId, ReportId};
use tallyline_workflows::api::model::{OcrDraft, OcrPage};

pub(crate) const MAX_PAGES: usize = 128;
pub(crate) const MAX_DOCUMENT: usize = 1024 * 1024;
pub(crate) const MAX_DRAFT: usize = 8 * MAX_DOCUMENT;

pub(crate) fn ownership_valid(db: &Connection) -> Result<bool, StorageError> {
    match ids(db) {
        Ok(_) => Ok(true),
        Err(StorageError::InvalidCache) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) fn ids(db: &Connection) -> Result<Vec<ReportId>, StorageError> {
    let ids = ordered_ids(db)?;
    for &id in &ids {
        checked_header(db, id)?;
    }
    Ok(ids)
}

pub(crate) fn claimed(db: &Connection, id: CaptureId) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM active_ocr_captures WHERE digest=?1)",
        [id.as_sha256()],
        |row| row.get(0),
    )
}

pub(crate) fn check_ownership_view(db: &Connection) -> Result<(), StorageError> {
    let intact: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM main.sqlite_schema
            WHERE type='view' AND name='active_ocr_captures' AND sql=?1)
         AND NOT EXISTS(
             SELECT 1 FROM ocr_pages p LEFT JOIN reports r ON r.id=p.report_id
             WHERE r.kind IS NOT 'ocr')",
        [crate::migration::OCR_OWNERSHIP_VIEW],
        |row| row.get(0),
    )?;
    if !intact {
        return Err(StorageError::InvalidCache);
    }
    Ok(())
}

pub(crate) fn ordered_ids(db: &Connection) -> Result<Vec<ReportId>, StorageError> {
    check_ownership_view(db)?;
    let mut query = db.prepare(
        "SELECT r.id FROM reports r LEFT JOIN report_recents recent ON recent.report_id=r.id
         WHERE r.kind='ocr' ORDER BY recent.changed_order DESC",
    )?;
    let rows = query.query_map([], |row| row.get::<_, i64>(0))?;
    rows.map(|row| {
        let id = u64::try_from(row?).map_err(|_| StorageError::InvalidCache)?;
        Ok(ReportId(id))
    })
    .collect()
}

pub(crate) struct CheckedHeader {
    pub(crate) value: Header,
    pub(crate) binding: [u8; 32],
    remaining: usize,
}

pub(crate) fn checked_header(db: &Connection, id: ReportId) -> Result<CheckedHeader, StorageError> {
    let header = header(db, id)?.ok_or(StorageError::InvalidCache)?;
    let report = i64::try_from(id.0).map_err(|_| StorageError::InvalidCache)?;
    let mut query = db.prepare(
        "SELECT ordinal,capture_sha256 FROM ocr_pages WHERE report_id=?1 ORDER BY ordinal",
    )?;
    let mut pages = query.query([report])?;
    for (index, expected) in header.value.pages().iter().enumerate() {
        let page = pages.next()?.ok_or(StorageError::InvalidCache)?;
        if usize::try_from(page.get::<_, i64>(0)?).ok() != Some(index)
            || page.get::<_, [u8; 32]>(1)? != expected.capture
        {
            return Err(StorageError::InvalidCache);
        }
    }
    if pages.next()?.is_some() {
        return Err(StorageError::InvalidCache);
    }
    Ok(header)
}

fn header(db: &Connection, id: ReportId) -> Result<Option<CheckedHeader>, StorageError> {
    let report = i64::try_from(id.0).map_err(|_| StorageError::InvalidCache)?;
    let limit = i64::try_from(MAX_DOCUMENT).map_err(|_| StorageError::InvalidCache)?;
    let record = db
        .query_row(
            "SELECT version, CASE WHEN r.id>0 AND phase='draft' AND octet_length(payload)<=?2
                    AND typeof(recent.changed_order)='integer' AND recent.changed_order>0
                    THEN payload END, ocr_sha256
             FROM reports r LEFT JOIN report_recents recent ON recent.report_id=r.id
             WHERE r.id=?1 AND kind='ocr'",
            (report, limit),
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<[u8; 32]>>(2)?,
                ))
            },
        )
        .optional()?;
    let Some(record) = record else {
        return Ok(None);
    };
    let (version, Some(payload), Some(digest)) = record else {
        return Err(StorageError::InvalidCache);
    };
    if ocr_header::binding(report, &payload) != digest {
        return Err(StorageError::InvalidCache);
    }
    let header: Header = serde_json::from_str(&payload).map_err(|_| StorageError::InvalidCache)?;
    if u64::try_from(version).ok() != Some(header.revision())
        || !(1..=MAX_PAGES).contains(&header.pages().len())
    {
        return Err(StorageError::InvalidCache);
    }
    Ok(Some(CheckedHeader {
        value: header,
        binding: digest,
        remaining: MAX_DRAFT - payload.len(),
    }))
}

pub(crate) fn read(db: &Connection, id: ReportId) -> Result<Option<OcrDraft>, StorageError> {
    let Some(CheckedHeader {
        value: header,
        remaining,
        binding,
    }) = header(db, id)?
    else {
        return Ok(None);
    };
    let report = i64::try_from(id.0).map_err(|_| StorageError::InvalidCache)?;
    let pages = read_pages(db, report, header.pages(), remaining)?;
    header.open(id, binding, pages).map(Some)
}

fn read_pages(
    db: &Connection,
    id: i64,
    expected: &[PageBinding],
    mut remaining: usize,
) -> Result<Vec<OcrPage>, StorageError> {
    let mut query = db.prepare(
        "SELECT ordinal,capture_sha256,pair_sha256,source_payload,
            EXISTS(SELECT 1 FROM processed_files f WHERE f.digest=p.capture_sha256 AND f.state='imported')
            AND NOT EXISTS(SELECT 1 FROM capture_queue q WHERE q.digest=p.capture_sha256)
            AND NOT EXISTS(SELECT 1 FROM capture_imports i WHERE i.digest=p.capture_sha256)
            AND (SELECT count(*) FROM active_ocr_captures a WHERE a.digest=p.capture_sha256)=1
         FROM ocr_pages p WHERE report_id=?1 ORDER BY ordinal",
    )?;
    let mut rows = query.query([id])?;
    let mut pages = Vec::with_capacity(expected.len());
    for (ordinal, commitment) in expected.iter().enumerate() {
        let row = rows.next()?.ok_or(StorageError::InvalidCache)?;
        let capture = CaptureId::from_sha256(row.get(1)?);
        let digest = ImageHash::new(row.get(2)?);
        let payload = row
            .get_ref(3)?
            .as_str()
            .map_err(|_| StorageError::InvalidCache)?;
        remaining = remaining
            .checked_sub(payload.len())
            .ok_or(StorageError::InvalidCache)?;
        if !row.get::<_, bool>(4)?
            || payload.len() > MAX_DOCUMENT
            || usize::try_from(row.get::<_, i64>(0)?).ok() != Some(ordinal)
            || ocr_header::commitment(capture, digest, payload) != commitment.digest
        {
            return Err(StorageError::InvalidCache);
        }
        let page = ocr_page::decode(capture, digest, payload)?;
        if !commitment.matches(&page) {
            return Err(StorageError::InvalidCache);
        }
        pages.push(page);
    }
    if rows.next()?.is_some() {
        return Err(StorageError::InvalidCache);
    }
    Ok(pages)
}
