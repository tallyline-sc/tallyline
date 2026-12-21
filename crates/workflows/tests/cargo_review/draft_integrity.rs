// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refusal of inconsistent OCR reports and snapshots after restart.

use super::{admit, database, evidence, fixture};
use std::path::Path;
use std::time::UNIX_EPOCH;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_adapter_storage::api::model::FileObservation;
use tallyline_adapter_storage::api::{DatabaseBackup, SqliteReferenceCache, StorageError};
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::OcrDraftError;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_cap_1d__a_report_blocks_rescans_even_with_a_stale_queue_entry() -> Result<(), String> {
    with_stored(|path, store, _| {
        let id = fixture::capture(1);
        assert!(store.processed_file(id).unwrap().is_some());
        assert!(store.review_source(id).unwrap().is_none());
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        let other = fixture::capture(3);
        admit(store, path, 3, fixture::NOW).unwrap();
        assert!(store.review_source(other).unwrap().is_some());
        assert_eq!(
            db.execute(
                "INSERT INTO capture_queue(digest,payload)
             SELECT ?1,payload FROM capture_queue WHERE digest=?2",
                (id.as_sha256(), other.as_sha256()),
            )
            .unwrap(),
            1
        );
        assert!(store.review_source(id).unwrap().is_none());
        db.execute_batch("DROP VIEW active_ocr_captures").unwrap();
        assert!(store.review_source(id).is_err());
    })
}

#[test]
fn a_lost_registration_cannot_allow_a_second_decode_for_an_open_report() {
    with_stored(|path, store, _| {
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        let id = fixture::capture(1);
        assert_eq!(
            db.execute(
                "DELETE FROM processed_files WHERE digest=?1",
                [id.as_sha256()]
            )
            .unwrap(),
            1
        );
        assert!(matches!(
            store.reserve_decode(FileObservation {
                id,
                path: &path.join("copy.png"),
                size: 100,
                modified: UNIX_EPOCH,
                observed: fixture::NOW,
            }),
            Err(StorageError::InvalidCache)
        ));
    })
    .unwrap();
}

pub(super) fn with_stored(
    check: impl FnOnce(&Path, &mut SqliteReferenceCache, ReportId),
) -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000))
        .map_err(|error| format!("{error:?}"))?;
    let draft = evidence()?;
    let staged = draft
        .stage(&mut copies)
        .map_err(|error| format!("{error:?}"))?;
    let mut store = database(path).map_err(|error| format!("{error:?}"))?;
    admit(&mut store, path, 1, fixture::NOW).map_err(|error| format!("{error:?}"))?;
    let id = store
        .create_ocr(&staged, &copies, fixture::NOW)
        .map_err(|error| format!("{error:?}"))?;
    check(path, &mut store, id);
    Ok(())
}

#[test]
fn a_missing_list_entry_does_not_hide_an_active_owner() {
    with_stored(|path, store, id| {
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        db.execute("DELETE FROM report_recents", []).unwrap();
        assert_eq!(store.ocr_drafts(), Err(OcrDraftError::Invalid));
        assert!(matches!(store.open_ocr(id), Err(OcrDraftError::Invalid)));
    })
    .unwrap();
}

#[test]
fn altered_headers_sources_and_bindings_are_refused() {
    for change in [
        r#"UPDATE reports SET payload=replace(payload,'"created_ms":1000000','"created_ms":1000001')
               WHERE instr(payload,'"created_ms":1000000')>0"#,
        "UPDATE ocr_pages SET source_payload=source_payload||' ' WHERE ordinal=0",
        "UPDATE ocr_pages SET pair_sha256=zeroblob(32) WHERE ordinal=1",
        "DELETE FROM ocr_pages WHERE ordinal=0",
        "INSERT INTO ocr_pages SELECT report_id, 2, zeroblob(32), pair_sha256, source_payload FROM ocr_pages WHERE ordinal=1",
        "DELETE FROM processed_files WHERE digest=(SELECT capture_sha256 FROM ocr_pages WHERE ordinal=0)",
        "UPDATE processed_files SET state='interrupted' WHERE digest=(SELECT capture_sha256 FROM ocr_pages WHERE ordinal=1)",
    ] {
        with_stored(|path, store, id| {
            let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
            assert_eq!(db.execute(change, []).unwrap(), 1);
            assert!(
                tallyline_adapter_storage::api::ocr_panel_owners(&path.join("test.db"), || false)
                    .is_err(),
                "{change}"
            );
            assert!(
                matches!(store.open_ocr(id), Err(OcrDraftError::Invalid)),
                "{change}"
            );
        })
        .unwrap();
    }
}

#[test]
fn a_snapshot_includes_field_evidence_and_requires_its_ownership_view() {
    with_stored(|path, store, id| {
        let snapshot = path.join("snapshot.db");
        assert_eq!(
            store.backup_into(&snapshot, fixture::NOW, Some(7)).unwrap(),
            28
        );
        DatabaseBackup::open(&snapshot).unwrap();
        let db = rusqlite::Connection::open(&snapshot).unwrap();
        let pages: i64 = db
            .query_row(
                "SELECT count(*) FROM ocr_pages WHERE report_id=?1",
                [i64::try_from(id.0).unwrap()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(pages, 2);

        db.execute("DROP VIEW active_ocr_captures", []).unwrap();
        drop(db);
        assert!(matches!(
            DatabaseBackup::open(&snapshot),
            Err(StorageError::InvalidBackup)
        ));
    })
    .unwrap();
}

#[test]
fn grouping_reads_the_bound_capture_times_independently_of_field_evidence() {
    use tallyline_shared_kernel::api::model::Timestamp;
    with_stored(|path, store, id| {
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        db.execute(
            "UPDATE ocr_pages SET source_payload='{}' WHERE ordinal=0",
            [],
        )
        .unwrap();
        let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
        for (seeds, elapsed) in [([3, 4], 600), ([5, 6], 601)] {
            let at = Timestamp::from_seconds(1_000 + elapsed);
            let sheet = super::super::captured_sheet(seeds, at).unwrap();
            let draft = sheet.draft_evidence().unwrap();
            let staged = draft.stage(&mut copies).unwrap();
            for seed in seeds {
                admit(store, path, seed, at).unwrap();
            }
            let created = store.create_ocr(&staged, &copies, at);
            if elapsed == 600 {
                assert_eq!(created, Err(OcrDraftError::Grouping));
                assert_eq!(store.ocr_drafts().unwrap(), [id]);
            } else {
                let other = created.unwrap();
                assert_eq!(store.ocr_drafts().unwrap(), [other, id]);
                assert_eq!(store.open_ocr(other).unwrap().unwrap().created_at, at);
            }
        }
        assert!(matches!(store.open_ocr(id), Err(OcrDraftError::Invalid)));
    })
    .unwrap();
}

#[test]
fn damaged_ownership_is_rejected_at_startup_and_before_backup() {
    for change in [
        "DELETE FROM ocr_pages WHERE ordinal=1",
        "UPDATE ocr_pages SET capture_sha256=zeroblob(32) WHERE ordinal=1",
        "UPDATE ocr_pages SET ordinal=7 WHERE ordinal=1",
        "UPDATE reports SET version=1",
        "UPDATE reports SET ocr_sha256=NULL",
        "DELETE FROM report_recents",
        "UPDATE report_recents SET changed_order=0",
        "DELETE FROM ocr_pages WHERE ordinal=0",
        "UPDATE reports SET ocr_sha256=NULL, kind='manual'",
    ] {
        with_stored(|path, store, _| {
            let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
            assert_eq!(db.execute(change, []).unwrap(), 1);
            let destination = path.join("second.db");
            assert!(
                matches!(
                    SqliteReferenceCache::open(path.join("test.db")),
                    Err(StorageError::InvalidCache)
                ),
                "{change}"
            );
            assert!(
                matches!(
                    store.backup_into(&destination, fixture::NOW, Some(7)),
                    Err(StorageError::InvalidCache)
                ),
                "{change}"
            );
            assert!(!destination.exists());
            assert_eq!(store.ocr_drafts(), Err(OcrDraftError::Invalid), "{change}");
        })
        .unwrap();
    }
}

#[test]
fn invalid_report_states_are_never_silently_removed_from_the_list() {
    with_stored(|path, store, id| {
        let db = rusqlite::Connection::open(path.join("test.db")).unwrap();
        for phase in ["drfat", "discarded"] {
            db.execute("UPDATE reports SET phase=?1", [phase]).unwrap();
            assert_eq!(store.ocr_drafts(), Err(OcrDraftError::Invalid));
            assert!(matches!(store.open_ocr(id), Err(OcrDraftError::Invalid)));
            assert!(matches!(
                SqliteReferenceCache::open(path.join("test.db")),
                Err(StorageError::InvalidCache)
            ));
            let active: u32 = db
                .query_row("SELECT count(*) FROM active_ocr_captures", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(active, 2);
        }
    })
    .unwrap();
}

#[test]
fn a_snapshot_missing_the_last_page_is_not_restorable() {
    with_stored(|path, store, _| {
        let snapshot = path.join("snapshot.db");
        store.backup_into(&snapshot, fixture::NOW, Some(7)).unwrap();
        let db = rusqlite::Connection::open(&snapshot).unwrap();
        assert_eq!(
            db.execute("DELETE FROM ocr_pages WHERE ordinal=1", [])
                .unwrap(),
            1
        );
        assert!(matches!(
            DatabaseBackup::open(&snapshot),
            Err(StorageError::InvalidBackup)
        ));
    })
    .unwrap();
}

#[test]
fn a_replaced_ownership_view_is_refused_when_saving_and_opening_backups() {
    const REPLACEMENT: &str = "DROP VIEW active_ocr_captures;
        CREATE VIEW active_ocr_captures AS SELECT capture_sha256 AS digest FROM ocr_pages WHERE 0";
    with_stored(|path, store, _| {
        let snapshot = path.join("snapshot.db");
        store.backup_into(&snapshot, fixture::NOW, Some(7)).unwrap();
        for file in [&snapshot, &path.join("test.db")] {
            rusqlite::Connection::open(file)
                .unwrap()
                .execute_batch(REPLACEMENT)
                .unwrap();
        }
        assert!(matches!(
            DatabaseBackup::open(&snapshot),
            Err(StorageError::InvalidBackup)
        ));
        assert!(matches!(
            SqliteReferenceCache::open(path.join("test.db")),
            Err(StorageError::InvalidCache)
        ));
        let destination = path.join("second.db");
        assert!(matches!(
            store.backup_into(&destination, fixture::NOW, Some(7)),
            Err(StorageError::InvalidBackup | StorageError::InvalidCache)
        ));
        assert!(!destination.exists());
    })
    .unwrap();
}
