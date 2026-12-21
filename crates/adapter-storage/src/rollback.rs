// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Startup admission of interrupted DELETE-mode transactions under the writer lease.

use crate::api::{SqliteReferenceCache, StorageError};
use crate::backup;
use crate::reference_cache;
use crate::rollback_files::{self, Pair, Sizes};
use crate::rollback_journal;
use std::fs::File;
use std::io;
use std::path::Path;

impl SqliteReferenceCache {
    /// Admits a working database on the storage worker under the application's writer lease.
    ///
    /// The capacity probe must reject non-local and linked directories.
    /// The link query must report the number of names for the supplied handle.
    ///
    /// # Errors
    /// Returns an inaccessible file, unsupported schema, restore marker or failed rollback check.
    pub fn admit_working_database(
        path: &Path,
        available: impl Fn(&Path) -> Option<u64>,
        link_count: fn(&File) -> io::Result<u64>,
    ) -> Result<(), StorageError> {
        let original = Pair::new(path);
        let Some(sizes) = original
            .lengths()
            .map_err(|error| refusal(StorageError::Filesystem(error)))?
        else {
            return Self::check_existing(path);
        };
        rollback_journal::require_header(&original.journal).map_err(refusal)?;
        require_interruption(path).map_err(refusal)?;
        recover(&original, sizes, available, link_count).map_err(refusal)?;
        Self::check_existing(path)
    }
}

fn refusal(error: StorageError) -> StorageError {
    match error {
        StorageError::UnsupportedSchema { .. }
        | StorageError::InvalidBackup
        | StorageError::RestoreRequired(_) => error,
        StorageError::Database(_)
        | StorageError::InvalidCache
        | StorageError::Filesystem(_)
        | StorageError::MigrationBackupRequired
        | StorageError::RollbackFailed(_) => StorageError::RollbackFailed(Box::new(error)),
    }
}

fn recover(
    original: &Pair<'_>,
    sizes: Sizes,
    available: impl Fn(&Path) -> Option<u64>,
    link_count: fn(&File) -> io::Result<u64>,
) -> Result<(), StorageError> {
    let directory = original
        .database
        .parent()
        .ok_or(StorageError::InvalidCache)?;
    if !sizes.fits(available(directory)) {
        return Err(StorageError::InvalidCache);
    }
    original
        .check_links(link_count)
        .map_err(StorageError::Filesystem)?;
    let (version, identity) = rollback_files::with_copy(directory, original, sizes, |probe| {
        rollback_journal::validate(&probe.journal, sizes.database)?;
        let version = recover_and_check(probe.database)?;
        rollback_journal::verify(&original.journal, probe.database)?;
        Ok(version)
    })?;
    if available(directory).is_none_or(|free| free < sizes.database)
        || !original
            .matches(sizes, &identity)
            .map_err(StorageError::Filesystem)?
    {
        return Err(StorageError::InvalidCache);
    }
    original
        .check_links(link_count)
        .map_err(StorageError::Filesystem)?;
    if recover_and_check(original.database)? != version {
        return Err(StorageError::InvalidCache);
    }
    Ok(())
}

fn require_interruption(path: &Path) -> Result<(), StorageError> {
    match SqliteReferenceCache::check_existing(path) {
        Err(error) if error.needs_rollback() => Ok(()),
        Err(error) => Err(error),
        Ok(()) => Err(StorageError::InvalidCache),
    }
}

fn recover_and_check(path: &Path) -> Result<u32, StorageError> {
    require_interruption(path)?;
    let mut connection = reference_cache::existing_writer(path)?;
    let transaction = connection.transaction()?;
    let version = backup::working_version(&transaction)?;
    if version == 0
        || transaction
            .prepare("PRAGMA foreign_key_check")?
            .exists([])?
    {
        return Err(StorageError::InvalidCache);
    }
    backup::verify(&transaction).map_err(invalid_working_copy)?;
    backup::verify_schema_objects(&transaction, version).map_err(invalid_working_copy)?;
    if version >= 19 {
        crate::draft_copy::verify_history(&transaction)?;
    }
    transaction.commit()?;
    connection
        .close()
        .map_err(|(_, error)| StorageError::Database(error))?;
    Ok(version)
}

fn invalid_working_copy(error: StorageError) -> StorageError {
    if matches!(error, StorageError::InvalidBackup) {
        StorageError::InvalidCache
    } else {
        error
    }
}
