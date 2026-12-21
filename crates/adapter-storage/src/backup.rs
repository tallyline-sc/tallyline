// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Consistent SQLite snapshots and public restore-marker inspection.

use crate::api::StorageError;
use crate::api::model::BackupMetadata;
use crate::reference_cache::{self, SqliteReferenceCache, timestamp};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::fs::OpenOptions;
use std::path::Path;
use tallyline_reference_data::api::model::CachedReference;
use tallyline_shared_kernel::api::model::Timestamp;

/// A verified snapshot with no migration or worker operations.
pub struct DatabaseBackup {
    connection: Connection,
    metadata: BackupMetadata,
}

impl DatabaseBackup {
    /// Inspects an existing SQLite snapshot in one read-only transaction.
    ///
    /// # Errors
    /// Returns an inaccessible file, unsupported schema, damaged snapshot or invalid marker.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let connection = reference_cache::read_only(path.as_ref())?;
        connection.execute_batch("BEGIN DEFERRED")?;
        let version = reference_cache::supported_version(&connection)?;
        let metadata = marker(&connection, version)?.ok_or(StorageError::InvalidBackup)?;
        verify(&connection)?;
        verify_schema_objects(&connection, version)?;
        verify_ownership(&connection, version, StorageError::InvalidBackup)?;
        Ok(Self {
            connection,
            metadata,
        })
    }

    /// Returns the original backup time and schema identities.
    pub fn metadata(&self) -> BackupMetadata {
        self.metadata
    }

    /// Reads the reference projection in the snapshot's schema.
    ///
    /// # Errors
    /// Returns a database error or incompatible reference records.
    pub fn load_references(&self) -> Result<Vec<CachedReference>, StorageError> {
        reference_cache::load_references(&self.connection)
    }
}

impl SqliteReferenceCache {
    /// Writes a new consistent backup, including committed WAL content and its marker.
    ///
    /// The application owns the single-writer lease and a pending backup-set directory.
    /// It supplies the same sampled time and configuration schema to the set writer.
    ///
    /// # Errors
    /// Returns an existing destination, filesystem failure, SQLite failure or invalid snapshot.
    pub fn backup_into(
        &mut self,
        destination: &Path,
        taken_at: Timestamp,
        configuration_schema: Option<u32>,
    ) -> Result<u32, StorageError> {
        let from_schema = working_version(&self.connection)?;
        if from_schema == 0 || configuration_schema == Some(0) {
            return Err(StorageError::InvalidBackup);
        }
        let filename = destination.to_str().ok_or_else(|| {
            StorageError::Filesystem(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "backup path is not valid Unicode",
            ))
        })?;
        let reserved = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)
            .map_err(StorageError::Filesystem)?;
        drop(reserved);
        self.connection.pragma_update(None, "synchronous", "FULL")?;
        self.connection.execute("VACUUM INTO ?1", [filename])?;
        let mut backup = Connection::open_with_flags(
            destination,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        backup.pragma_update(None, "journal_mode", "DELETE")?;
        backup.pragma_update(None, "synchronous", "FULL")?;
        verify(&backup)?;
        let version = reference_cache::supported_version(&backup)?;
        if version != from_schema {
            return Err(StorageError::InvalidBackup);
        }
        verify_ownership(&backup, version, StorageError::InvalidBackup)?;
        let transaction = backup.transaction()?;
        transaction.execute_batch("CREATE TABLE backup_meta(taken_at TEXT NOT NULL, from_version INTEGER NOT NULL, config_schema INTEGER);")?;
        transaction.execute(
            "INSERT INTO backup_meta(taken_at,from_version,config_schema) VALUES(?1,?2,?3)",
            (
                taken_at.millis().to_string(),
                from_schema,
                configuration_schema,
            ),
        )?;
        transaction.commit()?;
        verify(&backup)?;
        drop(backup);
        OpenOptions::new()
            .write(true)
            .open(destination)
            .map_err(StorageError::Filesystem)?
            .sync_all()
            .map_err(StorageError::Filesystem)?;
        Ok(from_schema)
    }

    /// Reads a restore marker without clearing it or inventing network observations.
    ///
    /// # Errors
    /// Returns a malformed marker or database read failure.
    pub fn backup_metadata(&self) -> Result<Option<BackupMetadata>, StorageError> {
        marker(
            &self.connection,
            reference_cache::supported_version(&self.connection)?,
        )
    }
}

pub(crate) fn working_version(connection: &Connection) -> Result<u32, StorageError> {
    let version = unmarked_version(connection)?;
    verify_ownership(connection, version, StorageError::InvalidCache)?;
    Ok(version)
}

pub(crate) fn unmarked_version(connection: &Connection) -> Result<u32, StorageError> {
    let version = reference_cache::supported_version(connection)?;
    if let Some(metadata) = marker(connection, version)? {
        return Err(StorageError::RestoreRequired(metadata));
    }
    Ok(version)
}

fn verify_ownership(
    connection: &Connection,
    version: u32,
    invalid: StorageError,
) -> Result<(), StorageError> {
    if version >= 21 && !crate::ocr_read::ownership_valid(connection)? {
        return Err(invalid);
    }
    Ok(())
}

fn marker(connection: &Connection, version: u32) -> Result<Option<BackupMetadata>, StorageError> {
    let kind: Option<String> = connection
        .query_row(
            "SELECT type FROM main.sqlite_schema WHERE name='backup_meta' COLLATE NOCASE",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match kind.as_deref() {
        None => Ok(None),
        Some("table") if version != 0 => read_marker(connection, version).map(Some),
        _ => Err(StorageError::InvalidBackup),
    }
}

fn read_marker(connection: &Connection, version: u32) -> Result<BackupMetadata, StorageError> {
    let mut statement = connection.prepare("SELECT * FROM main.backup_meta LIMIT 2")?;
    if !statement
        .column_names()
        .eq(["taken_at", "from_version", "config_schema"])
    {
        return Err(StorageError::InvalidBackup);
    }
    let mut rows = statement.query([])?;
    let row = rows.next()?.ok_or(StorageError::InvalidBackup)?;
    let raw: String = row.get(0).map_err(|_| StorageError::InvalidBackup)?;
    let taken_at = timestamp(&raw).map_err(|_| StorageError::InvalidBackup)?;
    let from_schema = row.get(1).map_err(|_| StorageError::InvalidBackup)?;
    let configuration_schema = row.get(2).map_err(|_| StorageError::InvalidBackup)?;
    if from_schema != version
        || configuration_schema == Some(0)
        || raw != taken_at.millis().to_string()
        || rows.next()?.is_some()
    {
        return Err(StorageError::InvalidBackup);
    }
    Ok(BackupMetadata {
        taken_at,
        from_schema,
        configuration_schema,
    })
}

pub(crate) fn verify_schema_objects(
    connection: &Connection,
    version: u32,
) -> Result<(), StorageError> {
    const COLUMNS: &str = r#"SELECT name, type, "notnull", dflt_value, pk, hidden
        FROM pragma_table_xinfo(?1, 'main') ORDER BY cid"#;
    let expected = Connection::open_in_memory()?;
    reference_cache::apply_migrations(&expected, 0, version)?;
    let mut objects = expected.prepare(
        "SELECT name,type FROM sqlite_schema WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%'",
    )?;
    let mut actual = connection
        .prepare("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type=?2 AND name=?1)")?;
    let mut required = expected.prepare(COLUMNS)?;
    let mut observed = connection.prepare(COLUMNS)?;
    for object in objects.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (name, kind) = object?;
        let exists: bool = actual.query_row((&name, kind), |row| row.get(0))?;
        if !exists {
            return Err(StorageError::InvalidBackup);
        }
        verify_columns(required.query([&name])?, observed.query([&name])?)?;
    }
    Ok(())
}

fn verify_columns(
    mut columns: rusqlite::Rows<'_>,
    mut present: rusqlite::Rows<'_>,
) -> Result<(), StorageError> {
    while let Some(column) = columns.next()? {
        let other = present.next()?.ok_or(StorageError::InvalidBackup)?;
        for index in 0..column.as_ref().column_count() {
            if column.get_ref(index)? != other.get_ref(index)? {
                return Err(StorageError::InvalidBackup);
            }
        }
    }
    if present.next()?.is_some() {
        return Err(StorageError::InvalidBackup);
    }
    Ok(())
}

pub(crate) fn verify(connection: &Connection) -> Result<(), StorageError> {
    let integrity: String = connection.pragma_query_one(None, "integrity_check")?;
    if integrity == "ok" {
        Ok(())
    } else {
        Err(StorageError::InvalidBackup)
    }
}
