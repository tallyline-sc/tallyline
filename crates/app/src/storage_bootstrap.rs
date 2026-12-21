// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Coordinated configuration and SQLite migration backups.

use crate::api::model::PreparedStorage;
use crate::capture_intake;
use std::io;
use tallyline_adapter_files::api::model::DirectoryIssueKind;
use tallyline_adapter_files::api::{BackupSetStore, ConfigFile, StorageLayout};
use tallyline_adapter_storage::api::{DatabaseBackup, SqliteReferenceCache, StorageError};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::BackgroundFailure;

/// Classifies a stopped storage worker without exposing paths or database errors.
pub fn storage_start_failure(layout: &StorageLayout, error: &io::Error) -> BackgroundFailure {
    match error
        .get_ref()
        .and_then(|source| source.downcast_ref::<StorageError>())
    {
        Some(error) if error.needs_rollback() => BackgroundFailure::RollbackRequired,
        Some(StorageError::RollbackFailed(_)) => BackgroundFailure::RollbackRequired,
        Some(StorageError::RestoreRequired(metadata)) => BackgroundFailure::RestoreRequired {
            taken_at: metadata.taken_at,
        },
        Some(StorageError::InvalidBackup) => BackgroundFailure::InvalidBackup,
        Some(StorageError::UnsupportedSchema { .. }) => newer_database(layout),
        Some(
            StorageError::Database(_)
            | StorageError::Filesystem(_)
            | StorageError::InvalidCache
            | StorageError::MigrationBackupRequired,
        )
        | None => {
            if error.kind() == io::ErrorKind::InvalidData {
                BackgroundFailure::StorageInvalid
            } else {
                BackgroundFailure::StorageUnavailable
            }
        }
    }
}

fn newer_database(layout: &StorageLayout) -> BackgroundFailure {
    let latest =
        BackupSetStore::new(layout.data().join("backup")).latest_database(|path, candidate| {
            DatabaseBackup::open(path).is_ok_and(|snapshot| {
                let metadata = snapshot.metadata();
                metadata.taken_at == candidate.taken_at
                    && metadata.from_schema == candidate.database_schema
                    && metadata.configuration_schema == candidate.config_schema
            })
        });
    match latest {
        Ok(Some(taken_at)) => BackgroundFailure::NewerDatabaseWithBackup { taken_at },
        Ok(None) => BackgroundFailure::NewerDatabase,
        Err(_) => {
            tracing::warn!("Backup directory could not be inspected");
            BackgroundFailure::NewerDatabase
        }
    }
}

struct BackupClock(Timestamp);
impl Clock for BackupClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// Prepares local storage with a joint backup before any existing config migration.
///
/// The caller holds the writer lease throughout admission and directory checks.
/// This blocking operation runs outside the UI and async runtime poll functions.
///
/// # Errors
/// Returns unsupported schemas, inaccessible storage or an incomplete coordinated backup.
pub fn initialise_storage(
    layout: &StorageLayout,
    clock: &impl Clock,
) -> io::Result<PreparedStorage> {
    let path = layout.config().join("settings.json");
    let database = layout.data().join("tallyline.db");
    SqliteReferenceCache::admit_working_database(
        &database,
        tallyline_adapter_platform::api::available_local_bytes,
        tallyline_adapter_platform::api::file_link_count,
    )
    .map_err(io::Error::other)?;
    let mut permissions_warning = false;
    for issue in layout.self_test() {
        match issue.kind {
            DirectoryIssueKind::PermissionsWarning => permissions_warning = true,
            DirectoryIssueKind::IoFailure => return Err(issue.error),
        }
    }
    let source = ConfigFile::new(path.clone()).backup_source()?;
    let mut backed_up = None;
    let backup_layout = layout.clone();
    let backup_clock = BackupClock(clock.now());
    let cache = if database.try_exists()? {
        Some(
            SqliteReferenceCache::open_with_migration_backup(&database, |cache, _| {
                let config = source
                    .as_ref()
                    .map(|source| (source.schema, source.bytes.as_slice()));
                BackupSetStore::new(layout.data().join("backup"))
                    .write(config, &backup_clock, |destination, taken_at| {
                        cache
                            .backup_into(
                                destination,
                                taken_at,
                                source.as_ref().map(|source| source.schema),
                            )
                            .map(Some)
                            .map_err(io::Error::other)
                    })
                    .map_err(StorageError::Filesystem)?;
                backed_up = source.clone();
                Ok(())
            })
            .map_err(io::Error::other)?,
        )
    } else {
        None
    };
    let cache = std::sync::Arc::new(std::sync::Mutex::new(cache));
    let backup_cache = std::sync::Arc::clone(&cache);
    let mut settings = ConfigFile::new(path.clone()).with_migration_backup(move |schema, bytes| {
        if let Some(source) = &backed_up {
            return if source.schema == schema && source.bytes == bytes {
                Ok(())
            } else {
                Err(io::Error::other(
                    "configuration changed after coordinated backup",
                ))
            };
        }
        let mut cache = backup_cache
            .lock()
            .map_err(|_| io::Error::other("storage coordinator lock failed"))?;
        let backups = BackupSetStore::new(backup_layout.data().join("backup"));
        match cache.as_mut() {
            Some(cache) => backups.write(
                Some((schema, bytes)),
                &backup_clock,
                |destination, taken_at| {
                    cache
                        .backup_into(destination, taken_at, Some(schema))
                        .map(Some)
                        .map_err(io::Error::other)
                },
            ),
            None => backups.backup_without_database(&backup_layout, schema, bytes, &backup_clock),
        }
        .map(|_| ())
    });
    settings.migrate()?;
    drop(settings);
    let cache = std::sync::Arc::try_unwrap(cache)
        .map_err(|_| io::Error::other("storage coordinator is still shared"))?
        .into_inner()
        .map_err(|_| io::Error::other("storage coordinator lock failed"))?;
    let mut cache = match cache {
        Some(cache) => cache,
        None => SqliteReferenceCache::open(&database).map_err(io::Error::other)?,
    };
    cache
        .recover_interrupted_decodes()
        .map_err(io::Error::other)?;
    let startup_issues = cache
        .refusal_counts()
        .map_err(io::Error::other)?
        .into_iter()
        .map(|(reason, count)| (capture_intake::refusal_issue(reason), count))
        .collect();
    Ok(PreparedStorage {
        permissions_warning,
        startup_issues,
        settings: ConfigFile::new(path),
        cache,
    })
}
