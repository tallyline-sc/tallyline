// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Size-bounded preparation of the exact evidence and decisions for one handover.

use super::{failure, unavailable};
use crate::api::StorageError;
use crate::ocr_header::{self, Header};
use crate::ocr_page;
use crate::ocr_read::{self, MAX_DOCUMENT, MAX_PAGES};
use crate::processed_files::choice;
use crate::version_observations;
use rusqlite::{Connection, params};
use std::collections::HashMap;
use tallyline_game::api::GameVersionHistory;
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};
use tallyline_workflows::api::model::{IncomingPages, OcrDraft, OcrDraftError, StagedEvidence};
use tallyline_workflows::api::observe_game_versions;

struct Page {
    capture: CaptureId,
    digest: ImageHash,
    payload: String,
}

pub(super) struct Prepared {
    header: Header,
    pages: Vec<Page>,
    remaining: usize,
}

impl Prepared {
    pub(super) fn fingerprint(&self) -> Result<[u8; 32], OcrDraftError> {
        Ok(ocr_header::binding(
            0,
            &self.header.encode().map_err(failure)?,
        ))
    }

    pub(super) fn worksheet(
        self,
        binding: [u8; 32],
    ) -> Result<OcrDraft<IncomingPages>, OcrDraftError> {
        let pages = self
            .pages
            .into_iter()
            .map(|page| ocr_page::decode(page.capture, page.digest, &page.payload).map_err(failure))
            .collect::<Result<_, _>>()?;
        self.header
            .open(IncomingPages, binding, pages)
            .map_err(failure)
    }

    pub(super) fn transfer(
        self,
        db: &Connection,
        id: i64,
        first: usize,
    ) -> Result<Header, OcrDraftError> {
        for (index, page) in self.pages.into_iter().enumerate() {
            transfer(
                db,
                id,
                first + index,
                page.capture,
                page.digest,
                &page.payload,
            )?;
        }
        Ok(self.header)
    }

    pub(super) fn insert(mut self, db: &Connection, now: Timestamp) -> Result<i64, OcrDraftError> {
        let header = self.header.at(now).map_err(failure)?;
        if header.len() > self.remaining {
            return Err(OcrDraftError::Invalid);
        }
        let id = insert_header(db, 0, &header)?;
        self.transfer(db, id, 0)?;
        Ok(id)
    }
}

pub(super) fn insert_header(
    db: &Connection,
    revision: i64,
    header: &str,
) -> Result<i64, OcrDraftError> {
    if header.len() > MAX_DOCUMENT {
        return Err(OcrDraftError::Invalid);
    }
    db.execute(
        "INSERT INTO reports(version,payload,kind) VALUES(?1,?2,'ocr')",
        (revision, header),
    )
    .map_err(unavailable)?;
    let id = db.last_insert_rowid();
    db.execute(
        "UPDATE reports SET ocr_sha256=?1 WHERE id=?2 AND kind='ocr'",
        params![ocr_header::binding(id, header), id],
    )
    .map_err(unavailable)?;
    crate::reports::insert_recent(db, id).map_err(unavailable)?;
    Ok(id)
}

pub(super) fn versions(db: &Connection) -> Result<GameVersionHistory, StorageError> {
    let mut history = GameVersionHistory::default();
    version_observations::replay(db, |event| {
        observe_game_versions(&mut history, &event).map_err(|_| StorageError::InvalidCache)
    })?;
    Ok(history)
}

pub(super) fn prepare(
    db: &Connection,
    staged: &StagedEvidence<'_>,
) -> Result<Prepared, OcrDraftError> {
    if !(1..=MAX_PAGES).contains(&staged.pages().len()) {
        return Err(OcrDraftError::Invalid);
    }
    let history = versions(db).map_err(failure)?;
    let versions = staged
        .draft()
        .scan_versions(&history)
        .ok_or(OcrDraftError::Conflict)?;
    let labels: HashMap<_, _> = versions
        .sources()
        .iter()
        .map(|scan| (scan.capture(), scan.version()))
        .collect();
    let mut pages = Vec::with_capacity(staged.pages().len());
    let mut remaining = ocr_read::MAX_DRAFT;
    let mut commitments = Vec::with_capacity(staged.pages().len());
    for (page, digest) in staged.pages() {
        let source = page.source();
        let capture = source.capture();
        let current = choice::queued(db, capture)
            .map_err(failure)?
            .filter(|&image| source.matches_import(image))
            .ok_or(OcrDraftError::Conflict)?;
        let version = labels.get(&capture).ok_or(OcrDraftError::Invalid)?;
        let payload = ocr_page::encode(page, current, *version).map_err(failure)?;
        if payload.len() > MAX_DOCUMENT {
            return Err(OcrDraftError::Invalid);
        }
        remaining = remaining
            .checked_sub(payload.len())
            .ok_or(OcrDraftError::Invalid)?;
        commitments.push(ocr_header::PageBinding::new(page, digest, &payload).map_err(failure)?);
        pages.push(Page {
            capture,
            digest,
            payload,
        });
    }
    let header = ocr_header::prepare(staged.draft(), commitments).map_err(failure)?;
    Ok(Prepared {
        header,
        pages,
        remaining: remaining.min(MAX_DOCUMENT),
    })
}

fn transfer(
    db: &Connection,
    id: i64,
    ordinal: usize,
    capture: CaptureId,
    digest: ImageHash,
    payload: &str,
) -> Result<(), OcrDraftError> {
    let ordinal = i64::try_from(ordinal).map_err(|_| OcrDraftError::Invalid)?;
    db.execute(
        "INSERT INTO ocr_pages(report_id,ordinal,capture_sha256,pair_sha256,source_payload)
         VALUES(?1,?2,?3,?4,?5)",
        params![id, ordinal, capture.as_sha256(), digest.bytes(), payload],
    )
    .map_err(unavailable)?;
    db.execute(
        "DELETE FROM capture_imports WHERE digest=?1",
        [capture.as_sha256()],
    )
    .map_err(unavailable)?;
    if db
        .execute(
            "DELETE FROM capture_queue WHERE digest=?1",
            [capture.as_sha256()],
        )
        .map_err(unavailable)?
        != 1
    {
        return Err(OcrDraftError::Conflict);
    }
    Ok(())
}
