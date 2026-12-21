// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commit a channel or timestamp against the exact queued image on screen.

use super::assignment;
use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{Connection, TransactionBehavior, params};
use tallyline_capture::api::model::{EnvironmentSource, FrozenAssignment, ImportedCapture};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

impl SqliteReferenceCache {
    /// Binds an explicit channel choice to a still-pending imported capture.
    ///
    /// # Errors
    /// Rejects stale decisions, changed origins, invalid transitions and unconfirmed writes.
    pub fn assign_capture(
        &mut self,
        expected: ImportedCapture,
        chosen: ImportedCapture,
    ) -> Result<(), StorageError> {
        let origin = expected.origin();
        if chosen.origin() != origin
            || !matches!(expected.assignment(), FrozenAssignment::Pending(_))
            || !matches!(
                chosen.assignment(),
                FrozenAssignment::Bound {
                    source: EnvironmentSource::User,
                    ..
                }
            )
        {
            return Err(StorageError::InvalidCache);
        }

        self.replace_queued(expected, chosen)
    }

    /// Replaces an uncertain file time while preserving the original file and channel choice.
    ///
    /// # Errors
    /// Rejects stale images, later times and failed writes.
    pub fn confirm_capture_time(
        &mut self,
        expected: ImportedCapture,
        at: Timestamp,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        if at > now {
            return Err(StorageError::InvalidCache);
        }
        let chosen = expected
            .confirm_time(at)
            .ok_or(StorageError::InvalidCache)?;
        self.replace_queued(expected, chosen)
    }

    fn replace_queued(
        &mut self,
        expected: ImportedCapture,
        chosen: ImportedCapture,
    ) -> Result<(), StorageError> {
        let origin = expected.origin();
        let digest = origin.id.as_sha256();
        let payload = assignment::encode(chosen)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = queued(&transaction, origin.id)?.ok_or(StorageError::InvalidCache)?;
        if current.origin() != origin || current.assignment() != expected.assignment() {
            return Err(StorageError::InvalidCache);
        }
        super::require_owner(transaction.execute(
            "UPDATE capture_queue SET payload=?2 WHERE digest=?1",
            params![digest, payload],
        )?)?;
        transaction.commit()?;
        Ok(())
    }
}

pub(crate) fn queued(
    connection: &Connection,
    id: CaptureId,
) -> Result<Option<ImportedCapture>, StorageError> {
    let mut query = connection.prepare(
        "SELECT q.payload FROM capture_queue q
         JOIN processed_files f ON f.digest=q.digest
         WHERE q.digest=?1 AND f.state='imported'",
    )?;
    let mut rows = query.query([id.as_sha256()])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let saved = row
        .get_ref(0)?
        .as_str()
        .map_err(|_| StorageError::InvalidCache)?;
    assignment::decode(id, saved).map(Some)
}
