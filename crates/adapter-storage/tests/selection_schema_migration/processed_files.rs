// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Upgrading a populated database to the processed-file register preserves submission history.

use super::{EIGHTEEN, exported_sqlite, schema_nineteen};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};

fn with_nineteen(name: &str, check: impl FnOnce(&Path, &Path)) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-19-{name}-{}", std::process::id()));
    fs::create_dir(&root).expect("isolated directory");
    let path = root.join("application.db");
    let backup = root.join("backup.db");
    exported_sqlite::restore(&path, EIGHTEEN, 18).expect("restore populated export");
    let mut db = Connection::open(&path).expect("open fixture");
    schema_nineteen::migrate(&mut db).expect("apply schema nineteen");
    drop(db);
    schema_nineteen::open(&path).expect("previous reader admits the fixture");
    check(&path, &backup);
    schema_nineteen::open(&backup).expect("previous reader admits the backup");
    super::assert_backup_metadata(&backup, 19);
    fs::remove_file(backup).expect("remove the test backup");
    fs::remove_file(path).expect("remove the test database");
    fs::remove_dir(root).expect("remove the empty test directory");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__nineteen_requires_backup_and_preserves_history_on_reopen() {
    with_nineteen("upgrade", |path, backup| {
        Connection::open(path).unwrap().execute(
            "INSERT OR REPLACE INTO ref_cache(endpoint,fetched_at,payload) VALUES('game_versions','12',?1)",
            [r#"{"live":"4.9","ptu":null}"#],
        ).unwrap();
        super::assert_backup_required(path);
        let mut store = super::upgrade(path, backup, 19).expect("upgrade to the current schema");
        store
            .restore_version_observations(|_| panic!("invented observation after migration"))
            .unwrap();
        super::assert_history(&mut store);
        drop(store);
        let migrated = fs::read(path).expect("read migrated bytes");
        assert!(matches!(
            schema_nineteen::open(path),
            Err(StorageError::UnsupportedSchema {
                found: 28,
                supported: 19
            })
        ));
        assert_eq!(fs::read(path).expect("refused reader"), migrated);
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("inspect register");
        let count: u32 = db
            .query_row("SELECT COUNT(*) FROM processed_files", [], |row| row.get(0))
            .expect("read register");
        assert_eq!(count, 0);
        drop(db);
        super::assert_history(&mut SqliteReferenceCache::open(path).expect("reopen database"));
    });
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__failed_register_creation_preserves_nineteen_and_its_backup() {
    with_nineteen("rollback", |path, backup| {
        Connection::open(path)
            .expect("open fixture")
            .execute_batch("CREATE TABLE processed_files(blocker INTEGER)")
            .expect("block register creation");
        let before = fs::read(path).expect("read original bytes");
        assert!(matches!(
            super::upgrade(path, backup, 19),
            Err(StorageError::Database(_))
        ));
        assert_eq!(fs::read(path).expect("read rolled-back bytes"), before);
        schema_nineteen::open(path).expect("previous reader admits the rolled-back database");
    });
}
