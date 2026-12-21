// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Age and absence checks for the original screenshot register.

use super::{FileObservation, ProcessedFile, require_owner};
use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{TransactionBehavior, params};
use std::num::{NonZeroU16, TryFromIntError};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

const PAGE_SIZE: usize = 32;

/// Minimum retention in full UTC calendar years, defaulting to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterRetention(NonZeroU16);

impl TryFrom<u16> for RegisterRetention {
    type Error = TryFromIntError;

    fn try_from(years: u16) -> Result<Self, Self::Error> {
        NonZeroU16::try_from(years).map(Self)
    }
}

impl Default for RegisterRetention {
    fn default() -> Self {
        Self(NonZeroU16::MIN)
    }
}

/// Evidence for the original name and any known copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginalPresence {
    /// The original or another copy is present.
    Present,
    /// The source or its parent could not be verified.
    Unknown,
    /// The authorised source confirms absence.
    Missing,
}

impl SqliteReferenceCache {
    /// Prunes expired registrations only after independent confirmation of absence.
    /// The source checks run outside the write transaction and must hold through the next write.
    ///
    /// # Errors
    /// Reports invalid records or unconfirmed deletions. Earlier deletions remain committed.
    pub fn prune_processed_files(
        &mut self,
        now: Timestamp,
        retention: RegisterRetention,
        mut cancelled: impl FnMut() -> bool,
        mut probe: impl FnMut(FileObservation<'_>) -> OriginalPresence,
    ) -> Result<u64, StorageError> {
        let now = i64::try_from(now.millis()).map_err(|_| StorageError::InvalidCache)?;
        let mut removed = 0;
        let mut after = None;
        while !cancelled() {
            let page = self.expiry_page(after, now, retention)?;
            if page.is_empty() {
                break;
            }
            for (id, entry) in page {
                after = Some(id);
                let Some(file) = entry else { continue };
                if cancelled() {
                    return Ok(removed);
                }
                let presence = probe(file.observation());
                if cancelled() {
                    return Ok(removed);
                }
                if presence == OriginalPresence::Missing {
                    removed += self.remove_missing(&file, &mut cancelled)?;
                }
            }
        }
        Ok(removed)
    }

    fn expiry_page(
        &self,
        after: Option<CaptureId>,
        now: i64,
        retention: RegisterRetention,
    ) -> Result<Vec<(CaptureId, Option<ProcessedFile>)>, StorageError> {
        let mut query = self.connection.prepare(
            "SELECT original_path,size,modified_s,modified_ns,observed_ms,state,digest,
                COALESCE(unixepoch(observed_ms/1000, 'unixepoch', ?2 || ' years', 'ceiling')
                    * 1000 + observed_ms%1000 <= ?3, 0)
                AND state!='decoding' AND attempt IS NULL
                AND NOT EXISTS(SELECT 1 FROM capture_queue q WHERE q.digest=f.digest)
                AND NOT EXISTS(SELECT 1 FROM capture_imports i WHERE i.digest=f.digest)
                AND NOT EXISTS(SELECT 1 FROM active_ocr_captures a WHERE a.digest=f.digest)
             FROM processed_files f WHERE digest>?1 ORDER BY digest LIMIT ?4",
        )?;
        let cursor = after
            .as_ref()
            .map_or(&[][..], |id| id.as_sha256().as_slice());
        let limit = i64::try_from(PAGE_SIZE).map_err(|_| StorageError::InvalidCache)?;
        let mut rows = query.query(params![cursor, retention.0.get(), now, limit])?;
        let mut page = Vec::with_capacity(PAGE_SIZE);
        while let Some(row) = rows.next()? {
            let id = CaptureId::from_sha256(row.get(6)?);
            let entry = row
                .get::<_, bool>(7)?
                .then(|| ProcessedFile::read(id, row))
                .transpose()?;
            page.push((id, entry));
        }
        Ok(page)
    }

    fn remove_missing(
        &mut self,
        file: &ProcessedFile,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Result<u64, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !file.unclaimed(&transaction)? || cancelled() {
            return Ok(0);
        }
        require_owner(transaction.execute(
            "DELETE FROM processed_files WHERE digest=?1",
            [file.id.as_sha256()],
        )?)?;
        transaction.commit()?;
        Ok(1)
    }
}
