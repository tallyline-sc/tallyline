// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable admission and ordered, repeatable delivery to the capture queue.

use super::{DecodePermit, assignment, require_owner};
use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{TransactionBehavior, params};
use std::io;
use tallyline_capture::api::model::ImportedCapture;
use tallyline_shared_kernel::api::model::CaptureId;
use tallyline_workflows::api::OUTBOX_BATCH_LIMIT;

impl SqliteReferenceCache {
    /// Commits a checked image, its imported mark and one pending notification together.
    ///
    /// # Errors
    /// Rejects different contents, lost ownership, non-file sources and unconfirmed writes.
    pub fn commit_capture(
        &mut self,
        permit: DecodePermit,
        image: ImportedCapture,
    ) -> Result<(), StorageError> {
        if permit.id != image.origin().id {
            return Err(StorageError::InvalidCache);
        }
        let payload = assignment::encode(image)?;
        let digest = permit.id.as_sha256();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_owner(transaction.execute(
            "UPDATE processed_files SET state='imported',attempt=NULL
             WHERE digest=?1 AND attempt=?2 AND state='decoding'",
            params![digest, permit.attempt],
        )?)?;
        transaction.execute(
            "INSERT INTO capture_queue(digest,payload) VALUES(?1,?2)",
            params![digest, payload],
        )?;
        transaction.execute("INSERT INTO capture_imports(digest) VALUES(?1)", [digest])?;
        transaction.commit()?;
        Ok(())
    }

    /// Streams all current images at startup and acknowledges notifications after delivery.
    /// The caller holds the writer lease and starts intake only after successful restoration.
    ///
    /// # Errors
    /// Rejects invalid queue entries and propagates delivery or acknowledgement failures.
    pub fn restore_captures(
        &mut self,
        mut deliver: impl FnMut(ImportedCapture) -> io::Result<()>,
    ) -> Result<(), StorageError> {
        let orphan: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM capture_imports e
                LEFT JOIN capture_queue q ON q.digest=e.digest WHERE q.position IS NULL)",
            [],
            |row| row.get(0),
        )?;
        if orphan {
            return Err(StorageError::InvalidCache);
        }
        let mut after = 0;
        loop {
            let page = self.capture_page(after)?;
            if page.is_empty() {
                return Ok(());
            }
            for (position, image, pending) in page {
                deliver(image).map_err(StorageError::Filesystem)?;
                if pending {
                    self.acknowledge_import(image.origin().id)?;
                }
                after = position;
            }
        }
    }

    /// Clears a pending notification after handing the image to the desktop.
    /// The image stays in the queue independently of delivery.
    ///
    /// # Errors
    /// Returns an error if delivery cannot be recorded.
    pub fn acknowledge_import(&mut self, id: CaptureId) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM capture_imports WHERE digest=?1",
            [id.as_sha256()],
        )?;
        Ok(())
    }

    fn capture_page(&self, after: i64) -> Result<Vec<(i64, ImportedCapture, bool)>, StorageError> {
        let mut query = self.connection.prepare(
            "SELECT q.position,q.digest,q.payload,f.state,e.digest IS NOT NULL
             FROM capture_queue q LEFT JOIN processed_files f ON f.digest=q.digest
             LEFT JOIN capture_imports e ON e.digest=q.digest
             WHERE q.position>?1 ORDER BY q.position LIMIT ?2",
        )?;
        let limit = i64::try_from(OUTBOX_BATCH_LIMIT).map_err(|_| StorageError::InvalidCache)?;
        let mut rows = query.query(params![after, limit])?;
        let mut page = Vec::with_capacity(OUTBOX_BATCH_LIMIT);
        while let Some(row) = rows.next()? {
            if !matches!(row.get_ref(3)?.as_str(), Ok("imported")) {
                return Err(StorageError::InvalidCache);
            }
            let id = CaptureId::from_sha256(row.get(1)?);
            let payload = row
                .get_ref(2)?
                .as_str()
                .map_err(|_| StorageError::InvalidCache)?;
            page.push((row.get(0)?, assignment::decode(id, payload)?, row.get(4)?));
        }
        Ok(page)
    }
}
