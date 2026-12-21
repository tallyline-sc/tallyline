// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Database admission before migration or normal work.

use super::TestDirectory;
use rusqlite::Connection;
use tallyline_adapter_storage::api::{DatabaseBackup, SqliteReferenceCache, StorageError};
use tallyline_shared_kernel::api::model::Timestamp;

#[test]
fn copied_database_is_never_an_ordinary_worker_database() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("tallyline.db");
    let mut source = SqliteReferenceCache::open(directory.0.join("original.db")).unwrap();
    source
        .backup_into(&path, Timestamp::from_millis(123), None)
        .unwrap();
    assert!(
        matches!(SqliteReferenceCache::open(&path), Err(StorageError::RestoreRequired(meta)) if meta.taken_at == Timestamp::from_millis(123))
    );
}

#[test]
fn an_old_snapshot_stops_before_the_migration_backup_callback() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("tallyline.db");
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("PRAGMA user_version=1;
        CREATE TABLE backup_meta(taken_at TEXT NOT NULL, from_version INTEGER NOT NULL, config_schema INTEGER);
        INSERT INTO backup_meta VALUES('1234',1,NULL);").unwrap();
    drop(writer);
    let mut called = false;
    let result = SqliteReferenceCache::open_with_migration_backup(&path, |_, _| {
        called = true;
        Ok(())
    });
    assert!(!called);
    assert!(matches!(result, Err(StorageError::RestoreRequired(meta)) if meta.from_schema == 1));
}

#[test]
fn a_damaged_marker_cannot_be_treated_as_an_unmarked_database() {
    for statement in [
        "CREATE TABLE backup_meta(taken_at TEXT, from_version INTEGER, config_schema INTEGER);",
        "CREATE TABLE Backup_Meta(x);",
        "CREATE VIEW backup_meta AS SELECT 1;",
    ] {
        let directory = TestDirectory::new().unwrap();
        let path = directory.0.join("tallyline.db");
        drop(SqliteReferenceCache::open(&path).unwrap());
        Connection::open(&path)
            .unwrap()
            .execute_batch(statement)
            .unwrap();
        assert!(matches!(
            SqliteReferenceCache::open(&path),
            Err(StorageError::InvalidBackup)
        ));
        assert!(matches!(
            DatabaseBackup::open(&path),
            Err(StorageError::InvalidBackup)
        ));
    }
}

#[test]
fn inspection_never_creates_a_database_or_accepts_a_working_copy() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("missing.db");
    assert!(DatabaseBackup::open(&path).is_err());
    assert!(!path.exists());
    drop(SqliteReferenceCache::open(&path).unwrap());
    assert!(matches!(
        DatabaseBackup::open(&path),
        Err(StorageError::InvalidBackup)
    ));
}

#[test]
fn marker_identity_must_match_the_snapshot() {
    for values in [
        "('+123',1,NULL)",
        "('120',2,3)",
        "('123',1,0)",
        "('1.5',1,NULL)",
        "('123',1,'x')",
        "('123',1,NULL),('123',1,NULL)",
    ] {
        let directory = TestDirectory::new().unwrap();
        let path = directory.0.join("tallyline.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!(
                "PRAGMA user_version=1;
             CREATE TABLE backup_meta(taken_at TEXT, from_version INTEGER, config_schema INTEGER);
             INSERT INTO backup_meta VALUES{values};"
            ))
            .unwrap();
        assert!(
            matches!(
                SqliteReferenceCache::open(&path),
                Err(StorageError::InvalidBackup)
            ),
            "{values}"
        );
        assert!(matches!(
            DatabaseBackup::open(&path),
            Err(StorageError::InvalidBackup)
        ));
    }
}
