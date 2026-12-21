// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Preservation of queue membership, observed versions and manual history across a Draft upgrade.

use super::{EIGHTEEN, exported_sqlite, schema_nineteen, schema_twenty};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use tallyline_adapter_storage::api::{DatabaseBackup, SqliteReferenceCache, StorageError};
use tallyline_reporting::api::{ReportHistoryRepository, ReportRepository, RepositoryError};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, ReportId};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{JobId, SubmissionRepositoryError};

const CAPTURE: CaptureId = CaptureId::from_sha256([42; 32]);

fn with_twenty(name: &str, check: impl FnOnce(&Path, &Path)) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-20-{name}-{}", std::process::id()));
    fs::create_dir(&root).expect("isolated directory");
    let path = root.join("application.db");
    let backup = root.join("backup.db");
    exported_sqlite::restore(&path, EIGHTEEN, 18).expect("restore populated export");
    let mut db = Connection::open(&path).expect("open fixture");
    schema_nineteen::migrate(&mut db).expect("apply schema nineteen");
    schema_twenty::migrate(&mut db).expect("apply schema twenty");
    populate(&db);
    drop(db);
    schema_twenty::open(&path).expect("previous reader admits the fixture");
    check(&path, &backup);
    schema_twenty::open(&backup).expect("previous reader admits the backup");
    super::assert_backup_metadata(&backup, 20);
    DatabaseBackup::open(&backup).expect("verify the original snapshot");
    fs::remove_file(backup).expect("remove the test backup");
    fs::remove_file(path).expect("remove the test database");
    fs::remove_dir(root).expect("remove the empty test directory");
}

fn populate(db: &Connection) {
    let path: &[u8] = if cfg!(windows) {
        b"WC\0:\0\\\0a\0.\0p\0n\0g\0"
    } else {
        b"U/a.png"
    };
    db.execute(
        "INSERT INTO processed_files VALUES(?1,?2,100,1,0,1100,'imported',NULL)",
        (CAPTURE.as_sha256(), path),
    )
    .unwrap();
    db.execute(
        "INSERT INTO capture_queue VALUES(4,?1,?2)",
        (CAPTURE.as_sha256(), r#"{"captured_ms":1000,"source":"file_name","uncertain":false,"assignment":{"bound":{"channel":"live","environment":"live","source":"path"}}}"#),
    )
    .unwrap();
    db.execute(
        "INSERT INTO capture_imports VALUES(?1)",
        [CAPTURE.as_sha256()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO version_observations VALUES(900,1200,'4.9',NULL)",
        [],
    )
    .unwrap();
}

fn assert_intake(store: &mut SqliteReferenceCache) {
    let file = store.processed_file(CAPTURE).unwrap().unwrap();
    assert_eq!(file.observation().size, 100);
    assert!(file.observation().path.ends_with("a.png"));
    let mut captures = Vec::new();
    store
        .restore_captures(|capture| {
            captures.push(capture.origin());
            Ok(())
        })
        .unwrap();
    assert_eq!(captures.len(), 1);
    assert_eq!(captures[0].id, CAPTURE);
    assert_eq!(captures[0].time.timestamp().millis(), 1000);
    let mut observed = Vec::new();
    store
        .restore_version_observations(|event| {
            assert_eq!(event.game_versions.unwrap().live, "4.9");
            observed.push(event.fetched_at.millis());
            Ok(())
        })
        .unwrap();
    assert_eq!(observed, [900, 1200]);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11_r_cap_1d__twenty_preserves_queue_and_manual_history_without_inventing_ocr() {
    with_twenty("upgrade", |path, backup| {
        super::assert_backup_required(path);
        let mut store = super::upgrade(path, backup, 20).expect("migrate after verified backup");
        super::assert_history(&mut store);
        assert_intake(&mut store);
        drop(store);
        let migrated = fs::read(path).unwrap();
        assert!(matches!(
            schema_twenty::open(path),
            Err(StorageError::UnsupportedSchema {
                found: 28,
                supported: 20
            })
        ));
        assert_eq!(fs::read(path).unwrap(), migrated);
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let counts: (u32, u32, u32) = db
            .query_row(
                "SELECT (SELECT count(*) FROM reports WHERE kind='manual'),
                        (SELECT count(*) FROM reports WHERE kind='ocr'),
                        (SELECT count(*) FROM ocr_pages)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(counts, (2, 0, 0));
        drop(db);
        let mut reopened = SqliteReferenceCache::open(path).unwrap();
        assert_intake(&mut reopened);
        super::assert_history(&mut reopened);
    });
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__failed_page_creation_rolls_back_the_report_change_and_preserves_twenty() {
    with_twenty("rollback", |path, backup| {
        Connection::open(path)
            .unwrap()
            .execute_batch("CREATE TABLE ocr_pages(blocker INTEGER)")
            .unwrap();
        let before = fs::read(path).unwrap();
        assert!(matches!(
            super::upgrade(path, backup, 20),
            Err(StorageError::Database(_))
        ));
        assert_eq!(fs::read(path).unwrap(), before);
        schema_twenty::open(path).expect("previous reader admits the rolled-back database");
    });
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_cap_7_r_nf_11__manual_paths_refuse_ocr_owners_even_with_a_manual_payload() {
    with_twenty("owners", |path, backup| {
        let mut store = super::upgrade(path, backup, 20).unwrap();
        let id = ReportId(2);
        let mut draft = store.load_draft(id).unwrap().unwrap();
        let version = draft.version();
        draft.add_commodity(CommodityId(45)).unwrap();
        let db = Connection::open(path).unwrap();
        db.execute("UPDATE reports SET kind='ocr' WHERE id=2", [])
            .unwrap();
        assert!(store.drafts().unwrap().is_empty());
        assert!(store.load_draft(id).unwrap().is_none());
        assert!(store.retained_report(id).unwrap().is_none());
        assert!(matches!(
            store.save_draft(&draft, version),
            Err(RepositoryError::Conflict)
        ));
        db.execute("UPDATE reports SET kind='ocr' WHERE id=1", [])
            .unwrap();
        assert!(matches!(
            store.load(JobId(1)),
            Err(SubmissionRepositoryError::Invalid)
        ));
        drop(db);
        drop(store);
        assert!(matches!(
            SqliteReferenceCache::open(path),
            Err(StorageError::InvalidCache)
        ));
    });
}
