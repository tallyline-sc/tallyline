// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! SQLite upgrade contracts for accepted submissions with editable UEX lifecycle evidence.

#![cfg(test)]

#[path = "support/exported_sqlite.rs"]
mod exported_sqlite;
#[path = "support/schema_seventeen_reader.rs"]
mod reader;

use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reference_data::api::model::LocalPriorProjection;
use tallyline_reporting::api::ReportHistoryRepository;
use tallyline_reporting::api::model::ReportState;
use tallyline_shared_kernel::api::model::{RowId, Timestamp};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    JobId, JobPhase, PayloadHash, RowEditability, UexReportStatus,
};
use tallyline_workflows::api::{
    EventOutbox, OutboxKind, ReceiptEnrichmentStore, SubmissionLifecycleStore,
    SubmissionQueueStore, SubmissionWithdrawalStore,
};

const SEVENTEEN: &str = include_str!("fixtures/schema-seventeen.json");

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__seventeen_requires_backup_and_preserves_editable_evidence() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-17-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("application.db");
    exported_sqlite::restore(&path, SEVENTEEN, 17).unwrap();
    reader::open(&path).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        SqliteReferenceCache::open(&path),
        Err(StorageError::MigrationBackupRequired)
    ));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(matches!(
        SqliteReferenceCache::open_with_migration_backup(&path, |_, _| {
            Err(StorageError::InvalidBackup)
        }),
        Err(StorageError::InvalidBackup)
    ));
    assert_eq!(fs::read(&path).unwrap(), before);

    let backup = root.join("backup.db");
    let mut store = upgrade(&path, &backup, 17).unwrap();
    assert_history(&mut store);
    drop(store);
    assert_backup(&backup);

    let migrated = fs::read(&path).unwrap();
    assert!(matches!(
        reader::open(&path),
        Err(StorageError::UnsupportedSchema {
            found: 19,
            supported: 17
        })
    ));
    assert_eq!(fs::read(&path).unwrap(), migrated);
    assert_history(&mut SqliteReferenceCache::open(&path).unwrap());
    fs::remove_dir_all(root).unwrap();
}

fn upgrade(path: &Path, backup: &Path, version: u32) -> Result<SqliteReferenceCache, StorageError> {
    SqliteReferenceCache::open_with_migration_backup(path, |cache, found| {
        assert_eq!(found, version);
        let saved = cache.backup_into(backup, Timestamp::from_seconds(1500), Some(7))?;
        assert_eq!(saved, version);
        Ok(())
    })
}

fn assert_backup(path: &Path) {
    reader::open(path).unwrap();
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let version: u32 = db.pragma_query_one(None, "user_version").unwrap();
    assert_eq!(version, 17);
    let marker: (u32, u32) = db
        .query_row(
            "SELECT from_version, config_schema FROM backup_meta",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(marker, (17, 7));
    let revision: i64 = db
        .query_row(
            "SELECT revision FROM submission_lifecycles WHERE job_id=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(revision, 3);
}

fn assert_history(store: &mut SqliteReferenceCache) {
    let job = SubmissionJobRepository::load(store, JobId(1))
        .unwrap()
        .unwrap();
    assert_eq!(job.phase(), JobPhase::Succeeded);
    assert_eq!(job.attempts().len(), 1);
    assert_eq!(job.attempts()[0].payload_hash(), PayloadHash::new([8; 32]));
    let released = store.released_report(job.id()).unwrap().unwrap();
    assert_eq!(released.state(), ReportState::Queued);
    assert_eq!(released.version(), 9);
    let report = store.retained_report(released.id()).unwrap().unwrap();
    assert_eq!(report.state(), ReportState::Submitted);
    assert_eq!(report.version(), 10);

    let mapping = store.receipt_mapping(job.id()).unwrap().unwrap();
    assert_eq!(mapping.receipts().len(), 1);
    let receipt = &mapping.receipts()[0];
    assert_eq!(receipt.id(), 123);
    assert_eq!(receipt.row(), RowId(1));
    assert_eq!(receipt.date_added(), Timestamp::from_seconds(900));
    let ledger = store.load_lifecycle(job.id()).unwrap().unwrap();
    assert_eq!(ledger.source(), &job);
    assert_eq!(ledger.revision(), 3);
    assert_eq!(ledger.receipts(), mapping.receipts());
    assert_eq!(
        ledger.manual_admitted_at(),
        Some(Timestamp::from_seconds(1002))
    );
    let observation = ledger.observation(receipt.row()).unwrap();
    assert_eq!(observation.receipt(), receipt);
    assert_eq!(observation.status(), UexReportStatus::Pending);
    assert_eq!(observation.editability(), RowEditability::Editable);
    assert_eq!(observation.checked_at(), Timestamp::from_seconds(1003));

    let history = store.accepted_history().unwrap();
    assert_eq!(history.records().len(), 1);
    assert_eq!(
        history.records()[0].projection(),
        LocalPriorProjection::Active
    );
    assert!(store.load_withdrawal(job.id()).unwrap().is_none());
    assert!(store.withdrawal_clearances().unwrap().is_empty());
    let events = store.pending_events().unwrap();
    assert_eq!(events.len(), 4);
    assert_eq!(events[3].kind(), OutboxKind::UexReportStatusChanged);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__failed_eighteen_rolls_back_the_whole_upgrade() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-rollback-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for (version, fixture) in [
        (16, include_str!("fixtures/schema-sixteen.json")),
        (17, SEVENTEEN),
    ] {
        let path = root.join(format!("schema-{version}.db"));
        let backup = root.join(format!("backup-{version}.db"));
        exported_sqlite::restore(&path, fixture, version).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE submission_withdrawals(blocker INTEGER)")
            .unwrap();
        let before = fs::read(&path).unwrap();
        assert!(matches!(
            upgrade(&path, &backup, version),
            Err(StorageError::Database(_))
        ));
        assert!(backup.is_file());
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    fs::remove_dir_all(root).unwrap();
}
