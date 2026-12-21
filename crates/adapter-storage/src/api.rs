// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! SQLite repository operations and failures.

pub mod model;

pub use crate::backup::DatabaseBackup;
pub use crate::ocr_panel_owners::ocr_panel_owners;
pub use crate::reference_cache::SqliteReferenceCache;

/// A reference database failure.
#[derive(Debug)]
pub enum StorageError {
    /// SQLite could not complete the operation.
    Database(rusqlite::Error),
    /// Persisted cache data or its schema is invalid.
    InvalidCache,
    /// A backup did not pass integrity or restore-marker validation.
    InvalidBackup,
    /// The copied snapshot requires recovery before normal work.
    RestoreRequired(model::BackupMetadata),
    /// The database file could not be inspected.
    Filesystem(std::io::Error),
    /// An existing schema cannot migrate without a coordinated backup.
    MigrationBackupRequired,
    /// An interrupted write could not be verified or recovered.
    RollbackFailed(Box<StorageError>),
    /// A newer application schema cannot be opened for writing.
    UnsupportedSchema {
        /// The persisted schema version.
        found: u32,
        /// The newest supported schema version.
        supported: u32,
    },
}

impl StorageError {
    /// Returns whether SQLite needs to roll back a hot journal before reading the database.
    #[must_use]
    pub fn needs_rollback(&self) -> bool {
        matches!(self, Self::Database(rusqlite::Error::SqliteFailure(code, _))
            if code.extended_code == rusqlite::ffi::SQLITE_READONLY_ROLLBACK)
    }
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(_) => formatter.write_str("reference database operation failed"),
            Self::InvalidBackup => formatter.write_str("database backup verification failed"),
            Self::RestoreRequired(_) => formatter.write_str("database backup requires recovery"),
            Self::MigrationBackupRequired => {
                formatter.write_str("database migration requires a coordinated backup")
            }
            Self::RollbackFailed(_) => {
                formatter.write_str("database rollback could not be verified")
            }
            Self::InvalidCache => formatter.write_str("reference cache data or schema is invalid"),
            Self::Filesystem(_) => formatter.write_str("reference database file is inaccessible"),
            Self::UnsupportedSchema { found, supported } => write!(
                formatter,
                "database schema {found} is newer than supported schema {supported}"
            ),
        }
    }
}
impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::RollbackFailed(error) => Some(error.as_ref()),
            Self::Database(error) => Some(error),
            Self::Filesystem(error) => Some(error),
            Self::InvalidCache
            | Self::InvalidBackup
            | Self::RestoreRequired(_)
            | Self::MigrationBackupRequired
            | Self::UnsupportedSchema { .. } => None,
        }
    }
}
impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}
