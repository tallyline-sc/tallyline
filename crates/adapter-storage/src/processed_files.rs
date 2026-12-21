// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Content-based reservations committed before the first pixel decode.

pub(crate) mod assignment;
pub(crate) mod choice;
mod path;
mod queue;
pub(crate) mod retention;
mod retry;
pub(crate) mod review_source;
pub(crate) mod state;

use state::{IntakeFailure, ProcessingState, Refusal};

use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

/// A checked source name and the bytes inspected through its handle.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FileObservation<'a> {
    /// Hash of the original encoded image.
    pub id: CaptureId,
    /// Absolute, private name supplied by the authorised opener.
    pub path: &'a Path,
    /// Encoded length in bytes.
    pub size: u64,
    /// Last change observed through the handle.
    pub modified: SystemTime,
    /// Time of registration, independent of the file's age.
    pub observed: Timestamp,
}

struct StoredObservation {
    original: Vec<u8>,
    size: i64,
    seconds: i64,
    nanos: u32,
    observed: i64,
}

impl StoredObservation {
    fn new(file: FileObservation<'_>) -> Result<Self, StorageError> {
        let original = path::encode(file.path)?;
        let modified = file
            .modified
            .duration_since(UNIX_EPOCH)
            .map_err(|_| StorageError::InvalidCache)?;
        let size = i64::try_from(file.size).map_err(|_| StorageError::InvalidCache)?;
        let seconds = i64::try_from(modified.as_secs()).map_err(|_| StorageError::InvalidCache)?;
        let observed =
            i64::try_from(file.observed.millis()).map_err(|_| StorageError::InvalidCache)?;
        Ok(Self {
            original,
            size,
            seconds,
            nanos: modified.subsec_nanos(),
            observed,
        })
    }
}

impl Debug for FileObservation<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("FileObservation(<private>)")
    }
}

/// A registered hash and its original source metadata, without image bytes.
pub struct ProcessedFile {
    id: CaptureId,
    path: PathBuf,
    size: u64,
    modified: SystemTime,
    observed: Timestamp,
    state: ProcessingState,
}

impl ProcessedFile {
    fn find(db: &Connection, id: CaptureId) -> Result<Option<Self>, StorageError> {
        let mut query = db.prepare(
            "SELECT original_path,size,modified_s,modified_ns,observed_ms,state
             FROM processed_files WHERE digest=?1",
        )?;
        let mut rows = query.query([id.as_sha256()])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        ProcessedFile::read(id, row).map(Some)
    }

    fn read(id: CaptureId, row: &Row<'_>) -> Result<Self, StorageError> {
        let unsigned = |column: usize| {
            u64::try_from(row.get::<_, i64>(column)?).map_err(|_| StorageError::InvalidCache)
        };
        let nanos: u32 = row.get(3)?;
        if nanos >= 1_000_000_000 {
            return Err(StorageError::InvalidCache);
        }
        let modified = UNIX_EPOCH
            .checked_add(Duration::new(unsigned(2)?, nanos))
            .ok_or(StorageError::InvalidCache)?;
        Ok(Self {
            id,
            path: path::decode(
                row.get_ref(0)?
                    .as_blob()
                    .map_err(|_| StorageError::InvalidCache)?,
            )?,
            size: unsigned(1)?,
            modified,
            observed: Timestamp::from_millis(unsigned(4)?),
            state: ProcessingState::parse(
                row.get_ref(5)?
                    .as_str()
                    .map_err(|_| StorageError::InvalidCache)?,
            )?,
        })
    }

    fn unclaimed(&self, connection: &Connection) -> Result<bool, StorageError> {
        let state = match self.state {
            ProcessingState::Decoding => return Ok(false),
            ProcessingState::Interrupted => "interrupted",
            ProcessingState::Imported => "imported",
            ProcessingState::Failed(reason) => reason.code(),
        };
        let stored = StoredObservation::new(self.observation())?;
        Ok(connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM processed_files
             WHERE digest=?1 AND state=?2 AND attempt IS NULL
             AND original_path=?3 AND size=?4 AND modified_s=?5 AND modified_ns=?6 AND observed_ms=?7
             AND NOT EXISTS(SELECT 1 FROM capture_queue WHERE digest=?1)
             AND NOT EXISTS(SELECT 1 FROM capture_imports WHERE digest=?1)
             AND NOT EXISTS(SELECT 1 FROM active_ocr_captures WHERE digest=?1))",
            params![self.id.as_sha256(), state, stored.original,
                stored.size, stored.seconds, stored.nanos, stored.observed],
            |row| row.get(0),
        )?)
    }

    /// Returns the original metadata for deliberate local inspection.
    #[must_use]
    pub fn observation(&self) -> FileObservation<'_> {
        FileObservation {
            id: self.id,
            path: &self.path,
            size: self.size,
            modified: self.modified,
            observed: self.observed,
        }
    }

    /// Returns the committed outcome at the time of this read.
    #[must_use]
    pub const fn state(&self) -> ProcessingState {
        self.state
    }
}

impl Debug for ProcessedFile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessedFile")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// The result of acquiring a digest for automatic decoding.
pub enum DecodeClaim {
    /// The caller owns the committed attempt.
    Acquired(DecodePermit),
    /// The existing row excludes this automatic attempt.
    Occupied(ProcessingState),
}

/// Ownership of one committed decode attempt, invalid after release or recovery.
pub struct DecodePermit {
    id: CaptureId,
    attempt: [u8; 16],
    previous: Option<Refusal>,
}

impl SqliteReferenceCache {
    /// Quarantines unfinished attempts once under the writer lease before intake starts.
    ///
    /// # Errors
    /// Returns an error if startup cannot exclude an automatic retry.
    pub fn recover_interrupted_decodes(&mut self) -> Result<(), StorageError> {
        self.connection.execute(
            "UPDATE processed_files SET state='interrupted',attempt=NULL WHERE state='decoding'",
            [],
        )?;
        Ok(())
    }

    /// Counts quarantined contents by reason without retrieving paths or image identities.
    ///
    /// # Errors
    /// Rejects unrecognised states and propagates database errors.
    pub fn refusal_counts(&self) -> Result<BTreeMap<Refusal, u64>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT state, COUNT(*) FROM processed_files
             WHERE state NOT IN ('imported','decoding') GROUP BY state",
        )?;
        let mut rows = statement.query([])?;
        let mut counts = BTreeMap::new();
        while let Some(row) = rows.next()? {
            let code = row
                .get_ref(0)?
                .as_str()
                .map_err(|_| StorageError::InvalidCache)?;
            let reason = ProcessingState::parse(code)?
                .refusal()
                .ok_or(StorageError::InvalidCache)?;
            let count =
                u64::try_from(row.get::<_, i64>(1)?).map_err(|_| StorageError::InvalidCache)?;
            counts.insert(reason, count);
        }
        Ok(counts)
    }

    /// Reads the first source for a digest without opening the image.
    ///
    /// # Errors
    /// Refuses unrecognised states, foreign path encodings and invalid metadata.
    pub fn processed_file(&self, id: CaptureId) -> Result<Option<ProcessedFile>, StorageError> {
        ProcessedFile::find(&self.connection, id)
    }

    /// Atomically checks the hash and commits the original path before decoding.
    ///
    /// # Errors
    /// Rejects invalid metadata and unconfirmed writes.
    pub fn reserve_decode(
        &mut self,
        file: FileObservation<'_>,
    ) -> Result<DecodeClaim, StorageError> {
        match self.insert_observation(file, None)? {
            Registration::Reserved(permit) => Ok(DecodeClaim::Acquired(permit)),
            Registration::Occupied(state) => Ok(DecodeClaim::Occupied(state)),
            Registration::Refused => Err(StorageError::InvalidCache),
        }
    }

    /// Records a header refusal unless another attempt already registered the bytes.
    ///
    /// # Errors
    /// Rejects invalid metadata and unconfirmed writes.
    pub fn record_refusal(
        &mut self,
        file: FileObservation<'_>,
        reason: IntakeFailure,
    ) -> Result<Option<ProcessingState>, StorageError> {
        match self.insert_observation(file, Some(reason))? {
            Registration::Refused => Ok(None),
            Registration::Occupied(state) => Ok(Some(state)),
            Registration::Reserved(_) => Err(StorageError::InvalidCache),
        }
    }

    fn insert_observation(
        &mut self,
        file: FileObservation<'_>,
        failure: Option<IntakeFailure>,
    ) -> Result<Registration, StorageError> {
        let state = failure.map_or("decoding", IntakeFailure::code);
        let stored = StoredObservation::new(file)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt: Option<Option<[u8; 16]>> = transaction
            .query_row(
                "INSERT INTO processed_files
                 (digest,original_path,size,modified_s,modified_ns,observed_ms,state,attempt)
             SELECT ?1,?2,?3,?4,?5,?6,?7,CASE WHEN ?7='decoding' THEN randomblob(16) END
             WHERE NOT EXISTS(SELECT 1 FROM active_ocr_captures WHERE digest=?1)
             ON CONFLICT(digest) DO NOTHING RETURNING attempt",
                params![
                    file.id.as_sha256(),
                    stored.original,
                    stored.size,
                    stored.seconds,
                    stored.nanos,
                    stored.observed,
                    state
                ],
                |row| row.get(0),
            )
            .optional()?;
        let claim = match attempt {
            Some(None) => Registration::Refused,
            Some(Some(attempt)) => Registration::Reserved(DecodePermit {
                id: file.id,
                attempt,
                previous: None,
            }),
            None => {
                let state: String = transaction
                    .query_row(
                        "SELECT state FROM processed_files WHERE digest=?1",
                        [file.id.as_sha256()],
                        |row| row.get(0),
                    )
                    .optional()?
                    .ok_or(StorageError::InvalidCache)?;
                Registration::Occupied(ProcessingState::parse(&state)?)
            }
        };
        transaction.commit()?;
        Ok(claim)
    }
}

enum Registration {
    Reserved(DecodePermit),
    Refused,
    Occupied(ProcessingState),
}

fn require_owner(changed: usize) -> Result<(), StorageError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(StorageError::InvalidCache)
    }
}
