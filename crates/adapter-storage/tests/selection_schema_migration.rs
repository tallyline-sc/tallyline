// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selected-copy migrations preserve the original whole-set Draft and its withdrawal history.

#![cfg(test)]

#[path = "support/exported_sqlite.rs"]
mod exported_sqlite;
#[path = "selection_schema_migration/ocr_pages.rs"]
mod ocr_pages;
#[path = "selection_schema_migration/price_review.rs"]
mod price_review;
#[path = "selection_schema_migration/processed_files.rs"]
mod processed_files;
#[path = "support/schema_eighteen_reader.rs"]
mod reader;
#[path = "support/schema_nineteen.rs"]
mod schema_nineteen;
#[path = "support/schema_twenty.rs"]
mod schema_twenty;

use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reference_data::api::model::{LocalPriorProjection, LocalPriorRevocation};
use tallyline_reporting::api::model::ReportState;
use tallyline_reporting::api::{ReportHistoryRepository, ReportRepository};
use tallyline_shared_kernel::api::model::{CommodityId, ReportId, RowId, Timestamp};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{JobId, SubmissionResolutionAction};
use tallyline_workflows::api::{EventOutbox, SubmissionWithdrawalStore};

const EIGHTEEN: &str = include_str!("fixtures/schema-eighteen.json");

fn upgrade(
    path: &Path,
    backup: &Path,
    expected: u32,
) -> Result<SqliteReferenceCache, StorageError> {
    SqliteReferenceCache::open_with_migration_backup(path, |cache, version| {
        assert_eq!(version, expected);
        let saved = cache.backup_into(backup, Timestamp::from_seconds(1500), Some(8))?;
        assert_eq!(saved, version);
        Ok(())
    })
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_nf_11__eighteen_preserves_whole_set_copies_and_later_withdrawals() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-18-{}", std::process::id()));
    fs::create_dir(&root).expect("isolated directory");
    let path = root.join("application.db");
    exported_sqlite::restore(&path, EIGHTEEN, 18).expect("restore original export");
    reader::open(&path).expect("readable by the original schema guard");
    assert_backup_required(&path);
    let backup = root.join("backup.db");
    drop(self::upgrade(&path, &backup, 18).expect("migrate after the backup"));
    reader::open(&backup).expect("backup retains the previous schema");
    assert_backup_metadata(&backup, 18);
    let migrated = fs::read(&path).expect("read migrated bytes");
    assert!(matches!(
        reader::open(&path),
        Err(StorageError::UnsupportedSchema {
            found: 28,
            supported: 18
        })
    ));
    assert_eq!(fs::read(&path).expect("refused reader"), migrated);
    self::assert_history(&mut SqliteReferenceCache::open(&path).expect("reopen migrated database"));
    fs::remove_file(backup).expect("remove the test backup");
    fs::remove_file(path).expect("remove the test database");
    fs::remove_dir(root).expect("remove the empty test directory");
}

fn assert_backup_required(path: &Path) {
    let before = fs::read(path).expect("read original database");
    assert!(matches!(
        SqliteReferenceCache::open(path),
        Err(StorageError::MigrationBackupRequired)
    ));
    assert_eq!(fs::read(path).expect("missing backup"), before);
    assert!(matches!(
        SqliteReferenceCache::open_with_migration_backup(path, |_, _| Err(
            StorageError::InvalidBackup
        )),
        Err(StorageError::InvalidBackup)
    ));
    assert_eq!(fs::read(path).expect("backup failed"), before);
}

fn assert_backup_metadata(backup: &Path, version: u32) {
    let db = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .expect("read the backup");
    let found: u32 = db.pragma_query_one(None, "user_version").expect("schema");
    assert_eq!(found, version);
    let metadata: (u32, u32) = db
        .query_row(
            "SELECT from_version,config_schema FROM backup_meta",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read backed-up schemas");
    assert_eq!(metadata, (version, 8));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11__failed_copy_migration_preserves_the_original_database_and_backup() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "tallyline-selection-rollback-{}",
        std::process::id()
    ));
    fs::create_dir(&root).expect("isolated directory");
    for (version, fixture) in [
        (17, include_str!("fixtures/schema-seventeen.json")),
        (18, EIGHTEEN),
    ] {
        let path = root.join(format!("schema-{version}.db"));
        let backup = root.join(format!("backup-{version}.db"));
        exported_sqlite::restore(&path, fixture, version).expect("restore original export");
        Connection::open(&path)
            .expect("open fixture")
            .execute_batch("CREATE TABLE submission_draft_copies(blocker INTEGER)")
            .expect("block schema creation");
        let before = fs::read(&path).expect("original bytes");
        assert!(matches!(
            self::upgrade(&path, &backup, version),
            Err(StorageError::Database(_))
        ));
        assert_eq!(fs::read(&path).expect("rolled-back bytes"), before);
        assert!(backup.is_file());
        if version == 18 {
            reader::open(&path).expect("previous reader accepts rolled-back database");
            reader::open(&backup).expect("previous reader accepts previous backup");
        }
        fs::remove_file(backup).expect("remove the test backup");
        fs::remove_file(path).expect("remove the test database");
    }
    fs::remove_dir(root).expect("remove the empty test directory");
}

fn assert_history(store: &mut SqliteReferenceCache) {
    let job = store
        .load(JobId(1))
        .expect("read origin")
        .expect("retained job");
    assert_eq!(job.revision(), 5);
    assert!(matches!(
        job.resolution_actions().last(),
        Some(SubmissionResolutionAction::RowsDuplicated { report: ReportId(2), rows, .. })
            if rows == &[RowId(2), RowId(3)]
    ));
    assert!(job.partial_copy_rows().is_none());
    let drafts = store.drafts().expect("read Drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].id(), ReportId(2));
    assert!(
        drafts[0]
            .rows()
            .iter()
            .map(|row| row.commodity())
            .eq([CommodityId(43), CommodityId(44)])
    );
    let source = store
        .retained_report(ReportId(1))
        .expect("read Report")
        .expect("original report");
    assert_eq!(source.state(), ReportState::Withdrawn);
    assert_eq!(source.withdrawn_rows(), &[RowId(1)]);
    let ledger = store
        .load_withdrawal(job.id())
        .expect("read removals")
        .expect("removal ledger");
    assert_eq!(ledger.revision(), 2);
    assert_eq!(store.withdrawal_clearances().expect("clearances").len(), 1);
    let history = store.accepted_history().expect("read accepted priors");
    assert_eq!(history.records().len(), 1);
    assert_eq!(
        history.records()[0].projection(),
        LocalPriorProjection::Revoked(LocalPriorRevocation::Withdrawn)
    );
    assert_eq!(store.pending_events().expect("outbox").len(), 7);
}
