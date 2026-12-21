// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Startup after copying a database snapshot.

use super::{FixedClock, TestDirectory};
use tallyline_adapter_files::api::StorageLayout;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::BackgroundFailure;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__a_copied_snapshot_stops_every_start_before_config_migration() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    let config = layout.config().join("settings.json");
    let settings = br#"{"schema_version":6,"app":{"theme":"light","onboarding_complete":true}}"#;
    std::fs::write(&config, settings).unwrap();
    let mut source = SqliteReferenceCache::open(directory.0.join("original.db")).unwrap();
    source
        .backup_into(&database, Timestamp::from_millis(1000), Some(6))
        .unwrap();
    let snapshot = std::fs::read(&database).unwrap();

    for _ in 0..2 {
        assert_eq!(
            startup_failure(&layout).unwrap(),
            BackgroundFailure::RestoreRequired {
                taken_at: Timestamp::from_millis(1000)
            }
        );
        assert_eq!(std::fs::read(&config).unwrap(), settings);
        assert_eq!(std::fs::read(&database).unwrap(), snapshot);
        assert!(!layout.data().join("backup/1234-v6").exists());
    }
}

#[test]
fn incompatible_database_and_corrupt_marker_have_distinct_startup_failures() {
    for (sql, expected) in [
        ("PRAGMA user_version=999", BackgroundFailure::NewerDatabase),
        (
            "CREATE TABLE backup_meta(x)",
            BackgroundFailure::InvalidBackup,
        ),
    ] {
        let directory = TestDirectory::new().unwrap();
        let layout = StorageLayout::portable(&directory.0);
        assert!(layout.self_test().is_empty());
        let database = layout.data().join("tallyline.db");
        rusqlite::Connection::open(&database)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
        let before = std::fs::read(&database).unwrap();
        assert_eq!(startup_failure(&layout).unwrap(), expected);
        assert_eq!(std::fs::read(database).unwrap(), before);
        assert!(!layout.config().join("settings.json").exists());
    }
}

struct SnapshotTime(u64);

impl tallyline_shared_kernel::api::Clock for SnapshotTime {
    fn now(&self) -> Timestamp {
        Timestamp::from_millis(self.0)
    }
}

fn save_snapshot(
    layout: &StorageLayout,
    source: &mut SqliteReferenceCache,
    time: u64,
) -> std::io::Result<std::path::PathBuf> {
    let store = tallyline_adapter_files::api::BackupSetStore::new(layout.data().join("backup"));
    store.write(
        Some((6, br#"{"schema_version":6}"#)),
        &SnapshotTime(time),
        |destination, taken_at| {
            source
                .backup_into(destination, taken_at, Some(6))
                .map(Some)
                .map_err(std::io::Error::other)
        },
    )
}

fn startup_failure(layout: &StorageLayout) -> Option<BackgroundFailure> {
    let error = tallyline_app::api::initialise_storage(layout, &FixedClock).err()?;
    Some(tallyline_app::api::storage_start_failure(layout, &error))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__older_reader_previews_the_newest_consistent_set_by_creation_order() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    let mut source = SqliteReferenceCache::open(&database).unwrap();
    let first = save_snapshot(&layout, &mut source, 500).unwrap();
    let latest = save_snapshot(&layout, &mut source, 100).unwrap();
    let store = tallyline_adapter_files::api::BackupSetStore::new(layout.data().join("backup"));
    store
        .write(
            Some((6, br#"{"schema_version":6}"#)),
            &SnapshotTime(900),
            |_, _| Ok(None),
        )
        .unwrap();
    drop(source);
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch("PRAGMA user_version=999")
        .unwrap();
    let before = std::fs::read(&database).unwrap();
    let preview = |time| BackgroundFailure::NewerDatabaseWithBackup {
        taken_at: Timestamp::from_millis(time),
    };
    assert_eq!(startup_failure(&layout).unwrap(), preview(100));
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let _busy = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(latest.join("manifest.json"))
            .unwrap();
        assert_eq!(startup_failure(&layout).unwrap(), preview(500));
    }
    std::fs::write(latest.join("settings.json"), br#"{"schema_version":7}"#).unwrap();
    assert_eq!(startup_failure(&layout).unwrap(), preview(500));
    std::fs::write(latest.join("settings.json"), br#"{"schema_version":6}"#).unwrap();
    rusqlite::Connection::open(latest.join("tallyline.db"))
        .unwrap()
        .execute_batch("DROP TABLE capture_queue")
        .unwrap();
    assert_eq!(startup_failure(&layout).unwrap(), preview(500));
    std::fs::copy(first.join("tallyline.db"), latest.join("tallyline.db")).unwrap();
    assert_eq!(startup_failure(&layout).unwrap(), preview(500));
    std::fs::write(first.join("tallyline.db"), b"broken snapshot").unwrap();
    assert_eq!(
        startup_failure(&layout).unwrap(),
        BackgroundFailure::NewerDatabase
    );
    assert_eq!(std::fs::read(&database).unwrap(), before);
    assert!(!layout.config().join("settings.json").exists());
    assert_eq!(
        std::fs::read_dir(layout.data().join("backup"))
            .unwrap()
            .count(),
        3
    );
}

#[test]
fn the_database_refusal_takes_precedence_when_both_schemas_are_newer() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let saved = br#"{"schema_version":999}"#;
    let config = layout.config().join("settings.json");
    std::fs::write(&config, saved).unwrap();
    rusqlite::Connection::open(layout.data().join("tallyline.db"))
        .unwrap()
        .execute_batch("PRAGMA user_version=999")
        .unwrap();
    assert_eq!(
        startup_failure(&layout),
        Some(BackgroundFailure::NewerDatabase)
    );
    assert_eq!(std::fs::read(config).unwrap(), saved);
}

#[test]
fn the_worker_checks_the_database_before_probing_other_directories() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    std::fs::create_dir_all(layout.data()).unwrap();
    std::fs::write(layout.cache(), b"unusable cache directory").unwrap();
    let path = layout.data().join("tallyline.db");
    let writer = rusqlite::Connection::open(&path).unwrap();
    writer.pragma_update(None, "user_version", 999).unwrap();
    assert_eq!(
        startup_failure(&layout),
        Some(BackgroundFailure::NewerDatabase)
    );
    assert!(!layout.config().exists());
    assert!(!layout.logs().exists());
    writer.pragma_update(None, "user_version", 0).unwrap();
    drop(writer);
    assert_eq!(
        startup_failure(&layout),
        Some(BackgroundFailure::StorageUnavailable)
    );
    let reader = rusqlite::Connection::open(&path).unwrap();
    let version: u32 = reader.pragma_query_one(None, "user_version").unwrap();
    assert_eq!(version, 0);
}

#[test]
fn a_closed_newer_database_in_wal_mode_keeps_its_directory_unchanged() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0.join("Sicherung #1 %23"));
    std::fs::create_dir_all(layout.data()).unwrap();
    let path = layout.data().join("tallyline.db");
    let writer = rusqlite::Connection::open(&path).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    writer.pragma_update(None, "user_version", 999).unwrap();
    drop(writer);
    let before = std::fs::read(&path).unwrap();
    assert_eq!(std::fs::read_dir(layout.data()).unwrap().count(), 1);
    assert_eq!(
        startup_failure(&layout),
        Some(BackgroundFailure::NewerDatabase)
    );
    assert_eq!(std::fs::read_dir(layout.data()).unwrap().count(), 1);
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[test]
fn the_pending_wal_version_counts_even_with_a_supported_main_database() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let path = layout.data().join("tallyline.db");
    drop(SqliteReferenceCache::open(&path).unwrap());
    let writer = rusqlite::Connection::open(&path).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    writer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    let before = std::fs::read(&path).unwrap();
    writer.pragma_update(None, "user_version", 999).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(
        startup_failure(&layout),
        Some(BackgroundFailure::NewerDatabase)
    );
    assert_eq!(std::fs::read(path).unwrap(), before);
}
