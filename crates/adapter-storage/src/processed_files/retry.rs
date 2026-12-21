// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exclusive retry of a prior refusal without releasing the automatic import guard.

use super::state::Refusal;
use super::{DecodePermit, IntakeFailure, ProcessedFile, require_owner};
use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{TransactionBehavior, params};
use tallyline_shared_kernel::api::model::CaptureId;

impl SqliteReferenceCache {
    /// Reads the next refusal with no capture or active report, in digest order.
    ///
    /// # Errors
    /// Refuses invalid metadata or a failed ownership check.
    pub fn next_refusal(
        &self,
        after: Option<CaptureId>,
    ) -> Result<Option<(ProcessedFile, Refusal)>, StorageError> {
        let mut query = self.connection.prepare(
            "SELECT original_path,size,modified_s,modified_ns,observed_ms,state,digest
             FROM processed_files WHERE digest>?1 AND state NOT IN ('imported','decoding')
             AND attempt IS NULL ORDER BY digest",
        )?;
        let cursor = after
            .as_ref()
            .map_or(&[][..], |id| id.as_sha256().as_slice());
        let mut rows = query.query([cursor])?;
        while let Some(row) = rows.next()? {
            let file = ProcessedFile::read(CaptureId::from_sha256(row.get(6)?), row)?;
            if let Some(candidate) = self.eligible(file)? {
                return Ok(Some(candidate));
            }
        }
        Ok(None)
    }

    /// Rechecks one refusal against the current queue and report owners.
    ///
    /// # Errors
    /// Refuses invalid metadata or a failed ownership check.
    pub fn retry_candidate(
        &self,
        id: CaptureId,
    ) -> Result<Option<(ProcessedFile, Refusal)>, StorageError> {
        match self.processed_file(id)? {
            Some(file) => self.eligible(file),
            None => Ok(None),
        }
    }

    fn eligible(
        &self,
        file: ProcessedFile,
    ) -> Result<Option<(ProcessedFile, Refusal)>, StorageError> {
        let Some(reason) = file.state.refusal() else {
            return Ok(None);
        };
        Ok(file.unclaimed(&self.connection)?.then_some((file, reason)))
    }

    /// Reserves only the selected refusal, returning `None` if it is no longer eligible.
    ///
    /// # Errors
    /// Returns an error on an invalid observation or an unconfirmed transition.
    pub fn reserve_retry(
        &mut self,
        selected: &ProcessedFile,
    ) -> Result<Option<DecodePermit>, StorageError> {
        let Some(previous) = selected.state.refusal() else {
            return Ok(None);
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !selected.unclaimed(&transaction)? {
            return Ok(None);
        }
        let attempt = transaction.query_row(
            "UPDATE processed_files SET state='decoding',attempt=randomblob(16)
             WHERE digest=?1 RETURNING attempt",
            [selected.id.as_sha256()],
            |row| row.get(0),
        )?;
        transaction.commit()?;
        Ok(Some(DecodePermit {
            id: selected.id,
            attempt,
            previous: Some(previous),
        }))
    }

    /// Restores the prior refusal or drops a new attempt after an inconclusive poll.
    ///
    /// # Errors
    /// Refuses a foreign or expired permit and an unconfirmed release.
    pub fn release_decode(&mut self, permit: DecodePermit) -> Result<(), StorageError> {
        match &permit.previous {
            Some(previous) => self.set_aside(&permit, previous),
            None => require_owner(self.connection.execute(
                "DELETE FROM processed_files WHERE digest=?1 AND attempt=?2 AND state='decoding'",
                params![permit.id.as_sha256(), permit.attempt],
            )?),
        }
    }

    /// Sets this attempt aside without exposing decoder output.
    ///
    /// # Errors
    /// Refuses a foreign or expired permit and an unconfirmed write.
    pub fn fail_decode(
        &mut self,
        permit: DecodePermit,
        reason: IntakeFailure,
    ) -> Result<(), StorageError> {
        self.set_aside(&permit, &Refusal::Failed(reason))
    }

    fn set_aside(&self, permit: &DecodePermit, refusal: &Refusal) -> Result<(), StorageError> {
        require_owner(self.connection.execute(
            "UPDATE processed_files SET state=?3,attempt=NULL
             WHERE digest=?1 AND attempt=?2 AND state='decoding'",
            params![permit.id.as_sha256(), permit.attempt, refusal.code()],
        )?)
    }
}
