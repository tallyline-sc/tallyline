// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Working database admission with a live SQLite rollback journal.

use super::{FixedClock, TestDirectory};
use std::path::Path;
use tallyline_adapter_files::api::StorageLayout;
use tallyline_adapter_platform::api::file_link_count;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::{initialise_storage, storage_start_failure};
use tallyline_ui::api::model::BackgroundFailure;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn interrupt(layout: &StorageLayout, source: &Path, setup: &str) -> TestResult {
    let path = source.join("work.db");
    if !path.try_exists()? {
        drop(SqliteReferenceCache::open(&path)?);
    }
    let mut writer = rusqlite::Connection::open(&path)?;
    writer.execute_batch(
        "PRAGMA journal_mode = DELETE;
         PRAGMA synchronous = FULL;
         PRAGMA cache_size = 3;
         CREATE TABLE example (value BLOB);
         INSERT INTO example VALUES ('committed');",
    )?;
    writer.execute_batch(setup)?;
    let transaction = writer.transaction()?;
    transaction.execute_batch(
        "UPDATE example SET value = 'incomplete';
         PRAGMA user_version = 1;
         INSERT INTO example VALUES (zeroblob(524288));",
    )?;
    std::fs::create_dir_all(layout.data())?;
    for (from, to) in [
        ("work.db", "tallyline.db"),
        ("work.db-journal", "tallyline.db-journal"),
    ] {
        std::fs::copy(source.join(from), layout.data().join(to))?;
    }
    transaction.rollback()?;
    Ok(())
}

#[test]
fn startup_recovers_the_last_committed_contents_and_needs_no_second_recovery() -> TestResult {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0.join("restart"));
    interrupt(&layout, &directory.0, "")?;
    let path = layout.data().join("tallyline.db");
    assert!(SqliteReferenceCache::check_existing(&path).is_err_and(|e| e.needs_rollback()));
    for _ in 0..2 {
        drop(initialise_storage(&layout, &FixedClock)?);
        assert!(!layout.data().join("tallyline.db-journal").try_exists()?);
        let reader = rusqlite::Connection::open(&path)?;
        let value: String = reader.query_one("SELECT value FROM example", [], |row| row.get(0))?;
        assert_eq!(value, "committed");
        assert_eq!(layout.data().read_dir()?.count(), 1);
    }
    Ok(())
}

fn refused(layout: &StorageLayout, expected: BackgroundFailure) -> TestResult {
    let path = layout.data().join("tallyline.db");
    let journal = layout.data().join("tallyline.db-journal");
    let before = std::fs::read(&path)?;
    let rollback = std::fs::read(&journal)?;
    let count = layout.data().read_dir()?.count();
    let error = initialise_storage(layout, &FixedClock)
        .err()
        .ok_or("writer admitted")?;
    assert!(std::fs::read(&path)? == before);
    assert!(std::fs::read(&journal)? == rollback);
    assert_eq!(layout.data().read_dir()?.count(), count);
    assert!(!layout.config().exists());
    assert_eq!(storage_start_failure(layout, &error), expected);
    Ok(())
}

#[test]
fn the_rolled_back_schema_and_markers_are_checked_before_touching_either_original() -> TestResult {
    for (setup, expected) in [
        ("PRAGMA user_version=999", BackgroundFailure::NewerDatabase),
        ("PRAGMA user_version=0", BackgroundFailure::RollbackRequired),
        ("PRAGMA user_version=-1", BackgroundFailure::RollbackRequired),
        ("PRAGMA foreign_keys=OFF;
          CREATE TABLE parent(id INTEGER PRIMARY KEY);
          CREATE TABLE child(fk INTEGER REFERENCES parent(id));
          INSERT INTO child VALUES(1);", BackgroundFailure::RollbackRequired),
        ("CREATE TABLE BACKUP_META(wrong INTEGER)", BackgroundFailure::InvalidBackup),
        ("DROP TABLE ref_cache", BackgroundFailure::RollbackRequired),
        ("ALTER TABLE processed_files RENAME COLUMN attempt TO bad_attempt",
          BackgroundFailure::RollbackRequired),
        ("ALTER TABLE ref_cache ADD COLUMN unexpected TEXT NOT NULL DEFAULT ''",
          BackgroundFailure::RollbackRequired),
        ("CREATE TABLE backup_meta(taken_at TEXT NOT NULL, from_version INTEGER, config_schema INTEGER);
          INSERT INTO backup_meta SELECT '1234', user_version, 7 FROM pragma_user_version;",
          BackgroundFailure::RestoreRequired { taken_at: tallyline_shared_kernel::api::model::Timestamp::from_millis(1234) }),
    ] {
        let directory = TestDirectory::new()?;
        let layout = StorageLayout::portable(&directory.0.join("restart"));
        interrupt(&layout, &directory.0, setup)?;
        refused(&layout, expected)?;
    }
    Ok(())
}

#[test]
fn uncertain_or_truncated_journals_are_left_in_place() -> TestResult {
    for damage in 0..9 {
        let directory = TestDirectory::new()?;
        let layout = StorageLayout::portable(&directory.0.join("restart"));
        interrupt(&layout, &directory.0, "")?;
        let journal = layout.data().join("tallyline.db-journal");
        let mut bytes = std::fs::read(&journal)?;
        match damage {
            0 => bytes.truncate(512),
            1 => *bytes.get_mut(12).ok_or("journal seed")? ^= 1,
            2 => bytes.extend_from_within(..8),
            3 => std::fs::write(layout.data().join("tallyline.db-shm"), b"foreign state")?,
            4 => std::fs::write(layout.data().join("tallyline.db-wal"), b"foreign state")?,
            5 => std::fs::create_dir(layout.data().join("rollback-check"))?,
            6 => *bytes.first_mut().ok_or("journal header")? = 0,
            7 => bytes.get_mut(..12).ok_or("journal prefix")?.fill(0),
            _ => bytes.clear(),
        }
        std::fs::write(&journal, bytes)?;
        refused(&layout, BackgroundFailure::RollbackRequired)?;
    }
    Ok(())
}

#[test]
fn the_recovered_old_schema_is_backed_up_before_migration() -> TestResult {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0.join("restart"));
    assert!(layout.self_test().is_empty());
    super::schema_fifteen_fixture::restore(&directory.0.join("work.db"))?;
    interrupt(&layout, &directory.0, "")?;
    let config = br#"{"schema_version":7,"app":{"theme":"dark","onboarding_complete":true}}"#;
    std::fs::write(layout.config().join("settings.json"), config)?;
    for _ in 0..2 {
        drop(initialise_storage(&layout, &FixedClock)?);
        let backups = layout.data().join("backup");
        assert_eq!(backups.read_dir()?.count(), 1);
        let backup = backups.join("1234-v7");
        assert_eq!(std::fs::read(backup.join("settings.json"))?, config);
        for (root, version) in [(backup.as_path(), 15), (layout.data(), 28)] {
            let reader = rusqlite::Connection::open_with_flags(
                root.join("tallyline.db"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            assert_eq!(
                reader.pragma_query_one::<i32>(None, "user_version")?,
                version
            );
            let row: String =
                reader.query_one("SELECT value FROM example", [], |row| row.get(0))?;
            assert_eq!(row, "committed");
        }
    }
    Ok(())
}

#[test]
fn no_probe_space_leaves_both_files_untouched() -> TestResult {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0.join("restart"));
    interrupt(&layout, &directory.0, "")?;
    let path = layout.data().join("tallyline.db");
    let journal = layout.data().join("tallyline.db-journal");
    let original = std::fs::read(&path)?;
    let records = std::fs::read(&journal)?;
    for free in [None, Some(0)] {
        assert!(
            SqliteReferenceCache::admit_working_database(
                &path,
                |root| {
                    assert_eq!(root, layout.data());
                    free
                },
                file_link_count
            )
            .is_err()
        );
        assert_eq!(layout.data().read_dir()?.count(), 2);
        assert!(std::fs::read(&path)? == original);
        assert!(std::fs::read(&journal)? == records);
    }
    Ok(())
}

#[test]
fn a_changed_original_after_the_private_rollback_blocks_the_live_rollback() -> TestResult {
    refuse_late_change(|target, _| {
        let mut bytes = std::fs::read(target)?;
        *bytes.last_mut().ok_or("empty file")? ^= 1;
        std::fs::write(target, bytes)?;
        Ok(())
    })
}

#[test]
fn a_new_hard_link_after_the_private_rollback_blocks_the_live_rollback() -> TestResult {
    refuse_late_change(|target, directory| {
        std::fs::hard_link(target, directory.join("additional"))?;
        Ok(())
    })
}

fn refuse_late_change(change: impl Fn(&Path, &Path) -> TestResult) -> TestResult {
    for name in ["tallyline.db", "tallyline.db-journal"] {
        let directory = TestDirectory::new()?;
        let layout = StorageLayout::portable(&directory.0.join("restart"));
        interrupt(&layout, &directory.0, "")?;
        let path = layout.data().join("tallyline.db");
        let target = layout.data().join(name);
        let expected = std::cell::Cell::new(None);
        let probes = std::cell::Cell::new(0);
        let result = SqliteReferenceCache::admit_working_database(
            &path,
            |root| {
                probes.set(probes.get() + 1);
                if probes.get() == 2 {
                    assert!(!root.join("rollback-check").exists());
                    change(&target, &directory.0).ok()?;
                    expected.set(Some(std::fs::read(&target).ok()?));
                }
                Some(u64::MAX)
            },
            file_link_count,
        );
        assert!(result.is_err());
        assert_eq!(probes.get(), 2);
        let changed = expected.into_inner().ok_or("change not applied")?;
        assert!(std::fs::read(target)? == changed);
        assert!(SqliteReferenceCache::check_existing(&path).is_err_and(|e| e.needs_rollback()));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_to_an_external_journal_is_never_used() -> TestResult {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0.join("restart"));
    interrupt(&layout, &directory.0, "")?;
    let journal = layout.data().join("tallyline.db-journal");
    let target = directory.0.join("external");
    std::fs::rename(&journal, &target)?;
    std::os::unix::fs::symlink(&target, &journal)?;
    refused(&layout, BackgroundFailure::RollbackRequired)?;
    assert!(journal.is_symlink());
    Ok(())
}

#[test]
fn a_second_name_for_the_live_files_blocks_recovery() -> TestResult {
    for name in ["tallyline.db", "tallyline.db-journal"] {
        let directory = TestDirectory::new()?;
        let layout = StorageLayout::portable(&directory.0.join("restart"));
        interrupt(&layout, &directory.0, "")?;
        std::fs::hard_link(layout.data().join(name), directory.0.join("additional"))?;
        refused(&layout, BackgroundFailure::RollbackRequired)?;
    }
    Ok(())
}

#[test]
fn unknown_link_counts_never_allow_a_live_rollback() -> TestResult {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0.join("restart"));
    interrupt(&layout, &directory.0, "")?;
    let path = layout.data().join("tallyline.db");
    assert!(
        SqliteReferenceCache::admit_working_database(
            &path,
            |_| Some(u64::MAX),
            |_| Err(std::io::ErrorKind::Unsupported.into()),
        )
        .is_err()
    );
    assert!(SqliteReferenceCache::check_existing(&path).is_err_and(|e| e.needs_rollback()));
    Ok(())
}
