// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Coordinated bootstrap contracts against real config and SQLite files.

#[path = "storage_bootstrap/journal.rs"]
mod journal;
#[path = "storage_bootstrap/restore.rs"]
mod restore;
#[path = "support/test_directory.rs"]
mod test_directory;
use tallyline_adapter_files::api::StorageLayout;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;

use test_directory::TestDirectory;

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_millis(1234)
    }
}

#[test]
fn the_size_preference_migrates_once_with_a_joint_backup() {
    use tallyline_workflows::api::AppSettingsStore;
    use tallyline_workflows::api::model::UiScale;

    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    drop(SqliteReferenceCache::open(layout.data().join("tallyline.db")).unwrap());
    let old = br#"{"schema_version":6,"app":{"theme":"light","onboarding_complete":true}}"#;
    std::fs::write(layout.config().join("settings.json"), old).unwrap();
    let mut first = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    let root = layout.data().join("backup");
    let previous = root.join("1234-v6");
    assert_eq!(std::fs::read(previous.join("settings.json")).unwrap(), old);
    assert!(previous.join("tallyline.db").exists());
    let loaded = first.settings.load().unwrap().settings;
    assert_eq!(loaded.ui_scale(), UiScale::Percent100);
    assert!(loaded.onboarding_complete());
    first
        .settings
        .save(&loaded.with_ui_scale(UiScale::Percent175))
        .unwrap();
    drop(first);
    let reopened = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    assert_eq!(
        reopened.settings.load().unwrap().settings.ui_scale(),
        UiScale::Percent175
    );
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 1);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__existing_database_and_exact_config_are_backed_up_together_before_migration() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    drop(SqliteReferenceCache::open(layout.data().join("tallyline.db")).unwrap());
    let previous=br#"{ "schema_version":3,"app":{"theme":"dark","onboarding_complete":true,"update_checks":true}}"#;
    std::fs::write(layout.config().join("settings.json"), previous).unwrap();
    let prepared = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    assert!(
        prepared
            .settings
            .load()
            .unwrap()
            .settings
            .onboarding_complete()
    );
    drop(prepared);
    let backup = layout.data().join("backup/1234-v3");
    assert_eq!(
        std::fs::read(backup.join("settings.json")).unwrap(),
        previous
    );
    let copy =
        tallyline_adapter_storage::api::DatabaseBackup::open(backup.join("tallyline.db")).unwrap();
    let marker = copy.metadata();
    assert_eq!(marker.taken_at, Timestamp::from_millis(1234));
    assert_eq!(marker.configuration_schema, Some(3));
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["database_schema"], 28);
    assert_eq!(manifest["config_schema"], 3);
    assert_eq!(manifest["database_file"], "tallyline.db");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__first_database_is_created_only_after_exact_config_only_backup() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let previous = br#"{"schema_version":2,"app":{"theme":"dark","onboarding_complete":false}}"#;
    std::fs::write(layout.config().join("settings.json"), previous).unwrap();
    drop(tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap());
    let backup = layout.data().join("backup/1234-v2");
    assert_eq!(
        std::fs::read(backup.join("settings.json")).unwrap(),
        previous
    );
    assert!(!backup.join("tallyline.db").exists());
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup.join("manifest.json")).unwrap()).unwrap();
    assert!(manifest["database_schema"].is_null());
    assert!(manifest["database_file"].is_null());
    assert!(layout.data().join("tallyline.db").exists());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__backup_failure_preserves_both_existing_files_and_refuses_startup() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    drop(SqliteReferenceCache::open(&database).unwrap());
    let original_database = std::fs::read(&database).unwrap();
    let previous = br#"{"schema_version":3,"app":{"theme":"dark","onboarding_complete":true}}"#;
    let settings = layout.config().join("settings.json");
    std::fs::write(&settings, previous).unwrap();
    std::fs::write(layout.data().join("backup"), b"foreign file").unwrap();
    assert!(tallyline_app::api::initialise_storage(&layout, &FixedClock).is_err());
    assert_eq!(std::fs::read(&settings).unwrap(), previous);
    assert_eq!(std::fs::read(&database).unwrap(), original_database);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__invalid_config_refuses_database_creation_and_current_bootstrap_does_not_backup() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let settings = layout.config().join("settings.json");
    std::fs::write(&settings, br#"{"schema_version":99}"#).unwrap();
    assert!(tallyline_app::api::initialise_storage(&layout, &FixedClock).is_err());
    assert!(!layout.data().join("tallyline.db").exists());
    std::fs::write(&settings, br#"{"schema_version":9}"#).unwrap();
    drop(tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap());
    drop(tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap());
    assert!(!layout.data().join("backup").exists());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__joint_schema_upgrades_reuse_only_the_exact_original_config_backup() {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    {
        let database = rusqlite::Connection::open(&database).unwrap();
        database.execute_batch("CREATE TABLE ref_cache(endpoint TEXT PRIMARY KEY,fetched_at TEXT NOT NULL,payload TEXT NOT NULL); CREATE TABLE ref_commodities(id INTEGER PRIMARY KEY,name TEXT NOT NULL,code TEXT NOT NULL,available_live INTEGER NOT NULL); PRAGMA user_version=1;").unwrap();
    }
    let previous=br#"{ "schema_version":3,"app":{"theme":"light","onboarding_complete":true,"update_checks":true}}"#;
    std::fs::write(layout.config().join("settings.json"), previous).unwrap();
    let mut prepared = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    let backup = layout.data().join("backup/1234-v3");
    assert_eq!(
        std::fs::read(backup.join("settings.json")).unwrap(),
        previous
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["database_schema"], 1);
    assert_eq!(manifest["config_schema"], 3);
    assert_eq!(
        std::fs::read_dir(layout.data().join("backup"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        prepared.settings.backup_source().unwrap().unwrap().schema,
        9
    );
    assert_eq!(
        prepared
            .cache
            .backup_into(
                &directory.0.join("after.db"),
                Timestamp::from_millis(2000),
                Some(9)
            )
            .unwrap(),
        28
    );
}

#[path = "../../adapter-storage/tests/support/schema_fifteen_fixture.rs"]
mod schema_fifteen_fixture;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11_r_nf_11__schema_fifteen_semantic_upgrade_backs_up_exact_database_and_current_config_together()
 {
    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    schema_fifteen_fixture::restore(&database).unwrap();
    let settings = layout.config().join("settings.json");
    let config = br#"{ "schema_version":9,"app":{"theme":"dark","onboarding_complete":true}}"#;
    std::fs::write(&settings, config).unwrap();
    let original = std::fs::read(&database).unwrap();
    let backup_root = layout.data().join("backup");
    std::fs::write(&backup_root, b"injected obstruction").unwrap();
    assert!(tallyline_app::api::initialise_storage(&layout, &FixedClock).is_err());
    assert_eq!(std::fs::read(&database).unwrap(), original);
    assert_eq!(std::fs::read(&settings).unwrap(), config);
    std::fs::remove_file(&backup_root).unwrap();
    let prepared = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    drop(prepared);
    let backup = backup_root.join("1234-v9");
    assert_eq!(std::fs::read(backup.join("settings.json")).unwrap(), config);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["database_schema"], 15);
    assert_eq!(manifest["config_schema"], 9);
    let db = rusqlite::Connection::open(backup.join("tallyline.db")).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        15
    );
    let history: String = db
        .query_row(
            "SELECT payload FROM submission_jobs WHERE id=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    drop(db);
    let current = rusqlite::Connection::open(&database).unwrap();
    assert_eq!(
        current
            .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        28
    );
    assert_eq!(
        current
            .query_row(
                "SELECT payload FROM submission_jobs WHERE id=1",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
        history
    );
    drop(current);
    drop(tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap());
    assert_eq!(std::fs::read_dir(&backup_root).unwrap().count(), 1);
}

#[test]
fn interrupted_decoding_is_quarantined_only_on_writer_startup() {
    use std::time::UNIX_EPOCH;
    use tallyline_adapter_storage::api::model::{
        DecodeClaim, FileObservation, IntakeFailure, ProcessingState,
    };
    use tallyline_shared_kernel::api::model::CaptureId;
    use tallyline_ui::api::model::ImportIssue;

    let directory = TestDirectory::new().unwrap();
    let layout = StorageLayout::portable(&directory.0);
    assert!(layout.self_test().is_empty());
    let database = layout.data().join("tallyline.db");
    let mut start = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
    assert!(start.startup_issues.is_empty());
    let original = directory.0.join("original.png");
    let file = FileObservation {
        id: CaptureId::from_sha256([3; 32]),
        path: &original,
        size: 77,
        modified: UNIX_EPOCH,
        observed: FixedClock.now(),
    };
    assert!(matches!(
        start.cache.reserve_decode(file).unwrap(),
        DecodeClaim::Acquired(_)
    ));
    let hdr = FileObservation {
        id: CaptureId::from_sha256([7; 32]),
        ..file
    };
    start.cache.record_refusal(hdr, IntakeFailure::Hdr).unwrap();
    let parallel = SqliteReferenceCache::open(&database).unwrap();
    assert_eq!(
        parallel.processed_file(file.id).unwrap().unwrap().state(),
        ProcessingState::Decoding,
    );
    drop(parallel);
    drop(start);
    for _ in 0..2 {
        let mut restart = tallyline_app::api::initialise_storage(&layout, &FixedClock).unwrap();
        assert_eq!(
            restart.startup_issues,
            [(ImportIssue::Interrupted, 1), (ImportIssue::Hdr, 1)].into()
        );
        let entry = restart.cache.processed_file(file.id).unwrap().unwrap();
        assert_eq!(entry.state(), ProcessingState::Interrupted);
        assert!(matches!(
            restart.cache.reserve_decode(file).unwrap(),
            DecodeClaim::Occupied(ProcessingState::Interrupted)
        ));
        assert_eq!(entry.observation(), file);
    }
}
