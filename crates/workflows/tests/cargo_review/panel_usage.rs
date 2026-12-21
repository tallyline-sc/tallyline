// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local accounting of OCR working copies across an interrupted handover.

use super::{admit, database, evidence, fixture};
use tallyline_adapter_files::api::{self as files, PanelCopies};
use tallyline_adapter_storage::api as storage;
use tallyline_workflows::api::OcrDraftStore;

#[test]
fn the_same_files_move_from_unassigned_to_protected_only_after_commit() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path();
    let db = path.join("test.db");
    let mut store = database(path).expect("working database");
    let directory = path.join("panels");
    let mut copies = PanelCopies::new(directory.clone(), 1024, |_| Some(1_000_000))
        .expect("private panel store");
    let draft = evidence().expect("two pages");
    let staged = draft.stage(&mut copies).expect("publish both pairs");
    let bytes: u64 = directory
        .read_dir()
        .expect("published files")
        .map(|entry| entry.expect("pair").metadata().expect("size").len())
        .sum();
    assert!(bytes > 0);
    let measure = || {
        let owners = storage::ocr_panel_owners(&db, || false).expect("verified ownership");
        files::ocr_panel_usage(path, owners, || false).expect("local inventory")
    };
    let before = measure();
    assert_eq!(before.open.files, 0);
    assert_eq!(before.unassigned.files, 2);
    assert_eq!(before.unassigned.bytes, bytes);
    admit(&mut store, path, 1, fixture::NOW).expect("second admission");
    let id = store
        .create_ocr(&staged, &copies, fixture::NOW)
        .expect("commit");
    let after = measure();
    assert_eq!(after.open, before.unassigned);
    assert_eq!(after.unassigned, before.open);
    assert_eq!(after.missing, 0);
    assert_eq!(after.unavailable, 0);
    assert_eq!(after.pending.files, 0);
    assert!(store.open_ocr(id).expect("readable").is_some());
    staged
        .verify(&copies)
        .expect("inventory leaves both pairs intact");
}

#[test]
fn pending_files_have_their_own_total_and_foreign_entries_are_not_counted() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path();
    let db = path.join("test.db");
    let _store = database(path).expect("working database");
    let directory = path.join("panels");
    let _copies =
        PanelCopies::new(directory.clone(), 1024, |_| Some(1024)).expect("panel directory");
    let digest = "ae".repeat(32);
    let pending = directory.join(format!("{digest}.4321-1023.pending"));
    std::fs::write(&pending, b"partial").expect("incomplete staging");
    for suffix in [
        "4321-1024.pending",
        "1--2.pending",
        "00-1.pending",
        "1-01.pending",
        "crop",
    ] {
        std::fs::write(directory.join(format!("{digest}.{suffix}")), [1; 100]).expect("unrelated");
    }
    let nested = directory.join(format!("{digest}.pair"));
    std::fs::create_dir(&nested).expect("not a file");
    std::fs::write(nested.join(format!("{digest}.pair")), [2; 100]).expect("nested");
    let owners = storage::ocr_panel_owners(&db, || false).expect("empty ownership");
    let usage = files::ocr_panel_usage(path, owners, || false).expect("count");
    assert_eq!(usage.pending.files, 1);
    assert_eq!(usage.pending.bytes, 7);
    assert_eq!(usage.unavailable, 1);
    assert_eq!(usage.unassigned.files, 0);
    assert_eq!(usage.missing, 0);
    assert_eq!(std::fs::read(pending).expect("kept"), b"partial");
}

#[test]
fn an_absent_directory_reports_missing_pairs_without_creating_any_files() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path();
    let db = path.join("test.db");
    assert!(storage::ocr_panel_owners(&db, || false).is_err());
    assert!(!db.exists());
    let mut store = database(path).expect("working database");
    let inventory = || {
        let owners = storage::ocr_panel_owners(&db, || false).expect("verified ownership");
        files::ocr_panel_usage(path, owners, || false).expect("local inventory")
    };
    let directory = path.join("panels");
    assert_eq!(inventory().missing, 0);
    assert!(!directory.exists());
    let mut copies = PanelCopies::new(directory.clone(), 1024, |_| Some(1_000_000))
        .expect("private panel store");
    let draft = evidence().expect("two pages");
    let staged = draft.stage(&mut copies).expect("publish both pairs");
    admit(&mut store, path, 1, fixture::NOW).expect("second admission");
    store
        .create_ocr(&staged, &copies, fixture::NOW)
        .expect("commit");
    assert!(storage::ocr_panel_owners(&db, || true).is_err());
    let owners = storage::ocr_panel_owners(&db, || false).expect("owners");
    assert!(files::ocr_panel_usage(path, owners, || true).is_err());
    std::fs::rename(&directory, path.join("offline")).expect("unavailable directory");
    let absent = inventory();
    assert_eq!(absent.missing, 2);
    assert_eq!(absent.open.bytes, 0);
    assert!(!directory.exists());
    std::fs::write(&directory, b"private").expect("blocked directory");
    let owners = storage::ocr_panel_owners(&db, || false).expect("owners");
    assert!(files::ocr_panel_usage(path, owners, || false).is_err());
}

#[test]
fn cancelling_before_any_entries_never_reports_a_successful_empty_check() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path();
    let db = path.join("test.db");
    let _store = database(path).expect("working database");
    assert!(storage::ocr_panel_owners(&db, || true).is_err());
    let owners = storage::ocr_panel_owners(&db, || false).expect("no owners");
    assert!(files::ocr_panel_usage(path, owners, || true).is_err());
    let _copies =
        PanelCopies::new(path.join("panels"), 1024, |_| Some(1024)).expect("panel directory");
    let owners = storage::ocr_panel_owners(&db, || false).expect("no owners");
    assert!(files::ocr_panel_usage(path, owners, || true).is_err());
}

#[test]
fn incomplete_rasters_are_not_counted_as_published_pairs() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path();
    let db = path.join("test.db");
    let _store = database(path).expect("working database");
    let directory = path.join("panels");
    let _copies =
        PanelCopies::new(directory.clone(), 1024, |_| Some(1024)).expect("panel directory");
    for length in [88, 92, 97] {
        let name = format!("{length:064x}.pair");
        std::fs::write(directory.join(name), vec![0; length]).expect("invalid length");
    }
    let owners = storage::ocr_panel_owners(&db, || false).expect("no owners");
    let usage = files::ocr_panel_usage(path, owners, || false).expect("inspect lengths");
    assert_eq!(usage.unassigned.files, 0);
    assert_eq!(usage.unavailable, 3);
}

#[test]
fn a_concurrent_writer_can_commit_and_invalidates_the_pending_totals() {
    super::integrity::with_stored(|path, writer, _| {
        let db = path.join("test.db");
        let mut seed = 3;
        let result = storage::ocr_panel_owners(&db, || {
            admit(writer, path, seed, fixture::NOW).expect("concurrent intake remains writable");
            seed += 1;
            false
        });
        assert!(result.is_err());
    })
    .expect("live database");
}

#[test]
fn retry_after_restart_reuses_only_verified_pairs_and_preserves_pending_files()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let db = path.join("test.db");
    let directory = path.join("panels");
    {
        let mut store = database(path)?;
        admit(&mut store, path, 1, fixture::NOW)?;
        let mut copies = PanelCopies::new(directory.clone(), 1024, |_| Some(1_000_000))
            .expect("create private directory");
        evidence()?
            .stage(&mut copies)
            .expect("interrupted handover");
    }
    let file = directory.read_dir()?.next().ok_or("pair")??.path();
    let pending = file.with_extension("1-0.pending");
    std::fs::write(&pending, b"partial")?;
    let mut store = storage::SqliteReferenceCache::open(db.clone())?;
    let inventory = || {
        let owners = storage::ocr_panel_owners(&db, || false).expect("stored owners");
        files::ocr_panel_usage(path, owners, || false).expect("accounting")
    };
    let before = inventory();
    assert_eq!(before.unassigned.files, 2);
    assert_eq!(before.pending.files, 1);
    let mut copies = PanelCopies::new(directory, 1024, |_| None).expect("existing directory");
    let draft = evidence()?;
    let mut bytes = std::fs::read(&file)?;
    *bytes.last_mut().ok_or("empty pair")? ^= 1;
    std::fs::write(&file, &bytes)?;
    assert!(matches!(
        draft.stage(&mut copies),
        Err(tallyline_workflows::api::model::PanelCopyFailure::MissingOrChanged)
    ));
    assert!(store.ocr_drafts().expect("draft list").is_empty());
    assert!(std::fs::read(&file)? == bytes);
    *bytes.last_mut().ok_or("empty pair")? ^= 1;
    std::fs::write(&file, &bytes)?;
    let staged = draft
        .stage(&mut copies)
        .expect("verified reuse without new writes");
    store
        .create_ocr(&staged, &copies, fixture::NOW)
        .expect("handover");
    let after = inventory();
    assert_eq!(after.open, before.unassigned);
    assert_eq!(after.unassigned.files, 0);
    assert_eq!(after.pending, before.pending);
    assert_eq!(std::fs::read(pending)?, b"partial");
    Ok(())
}
