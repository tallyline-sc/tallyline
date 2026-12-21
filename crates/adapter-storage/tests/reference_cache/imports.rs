// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic admission, notification and restoration of folder images.

use super::TestDirectory;
use std::time::UNIX_EPOCH;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::{
    DecodeClaim, FileObservation, IntakeFailure, ProcessingState, Refusal,
};
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, EnvironmentChoice, FileArrival, FolderEvidence, ImportedCapture,
};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, UexEnvironment};

#[test]
fn completed_files_reopen_in_order_with_their_original_time_and_channel_decisions() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Ptu, UexEnvironment::Live);
    let at = Timestamp::from_millis(4_567);
    let time = CaptureTime::from_resolution(None, at, FileArrival::Imported, Default::default());
    let mut expected = Vec::new();
    for (byte, choice) in [
        (9, EnvironmentChoice::Fixed(GameEnvironment::Ptu)),
        (5, EnvironmentChoice::Automatic),
        (2, EnvironmentChoice::AskEveryImage),
    ] {
        let id = CaptureId::from_sha256([byte; 32]);
        let image = ImportedCapture::from_folder(
            CaptureOrigin { id, time },
            FolderEvidence {
                choice,
                from_path: Some(GameEnvironment::Live),
                observed_at_capture: (byte == 5).then_some(GameEnvironment::Eptu),
            },
            &mapping,
        );
        let file = FileObservation {
            id,
            path: &area.0.join(format!("private-{byte}.png")),
            size: 23,
            modified: UNIX_EPOCH,
            observed: Timestamp::from_seconds(100),
        };
        let DecodeClaim::Acquired(permit) = store.reserve_decode(file).unwrap() else {
            panic!("missing permit");
        };
        store.commit_capture(permit, image).unwrap();
        assert_eq!(
            store.processed_file(id).unwrap().unwrap().state(),
            ProcessingState::Imported
        );
        expected.push((image.origin(), image.assignment()));
    }
    drop(store);
    let mut reopened = SqliteReferenceCache::open(&database).unwrap();
    assert!(reopened.refusal_counts().unwrap().is_empty());
    let reader = rusqlite::Connection::open(&database).unwrap();
    let outstanding = || {
        reader.query_row("SELECT COUNT(*) FROM capture_imports", [], |row| {
            row.get::<_, u32>(0)
        })
    };
    assert!(
        reopened
            .restore_captures(|_| Err(std::io::Error::other("receiver closed")))
            .is_err()
    );
    assert_eq!(outstanding().unwrap(), 3);
    let keep_queued = |cache: &mut SqliteReferenceCache| {
        cache.prune_processed_files(
            Timestamp::from_seconds(50_000_000),
            Default::default(),
            || false,
            |_| panic!("queued images must never be probed"),
        )
    };
    assert_eq!(keep_queued(&mut reopened).unwrap(), 0);
    let mut received = Vec::new();
    reopened
        .restore_captures(|image| {
            received.push((image.origin(), image.assignment()));
            Ok(())
        })
        .unwrap();
    assert_eq!(received, expected);
    assert_eq!(outstanding().unwrap(), 0);
    assert_eq!(keep_queued(&mut reopened).unwrap(), 0);
    received.clear();
    reopened
        .restore_captures(|image| {
            received.push((image.origin(), image.assignment()));
            Ok(())
        })
        .unwrap();
    assert_eq!(received, expected);
}

#[test]
fn an_event_failure_rolls_back_both_the_mark_and_the_capture() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let id = CaptureId::from_sha256([1; 32]);
    let file = FileObservation {
        id,
        path: &area.0.join("private.png"),
        size: 12,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1),
    };
    let time = CaptureTime::from_resolution(
        None,
        file.observed,
        FileArrival::Imported,
        Default::default(),
    );
    let image = ImportedCapture::from_folder(
        CaptureOrigin { id, time },
        Default::default(),
        &Default::default(),
    );
    let DecodeClaim::Acquired(permit) = store.reserve_decode(file).unwrap() else {
        panic!("missing permit");
    };
    let writer = rusqlite::Connection::open(&database).unwrap();
    writer
        .execute_batch(
            "CREATE TRIGGER refuse_import BEFORE INSERT ON capture_imports
        BEGIN SELECT RAISE(FAIL,'refuse notification'); END;",
        )
        .unwrap();
    assert!(store.commit_capture(permit, image).is_err());
    assert_eq!(
        store.processed_file(id).unwrap().unwrap().state(),
        ProcessingState::Decoding
    );
    store
        .restore_captures(|_| panic!("published before commit"))
        .unwrap();
    store.recover_interrupted_decodes().unwrap();
    assert_eq!(
        store.processed_file(id).unwrap().unwrap().state(),
        ProcessingState::Interrupted
    );
}

#[test]
fn a_broken_import_reference_blocks_restore_before_publication() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let writer = rusqlite::Connection::open(&database).unwrap();
    writer
        .execute_batch(
            "PRAGMA foreign_keys=OFF;
        INSERT INTO capture_imports(digest) VALUES(zeroblob(32));",
        )
        .unwrap();
    assert!(
        store
            .restore_captures(|_| panic!("published a dangling event"))
            .is_err()
    );
}

#[test]
fn refusals_count_distinct_files_and_reclassify_interrupted_and_retried_decodes() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let source = area.0.join("private.png");
    let file = FileObservation {
        id: CaptureId::from_sha256([1; 32]),
        path: &source,
        size: 12,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1),
    };
    assert!(matches!(
        store.reserve_decode(file).unwrap(),
        DecodeClaim::Acquired(_)
    ));
    for (byte, reason) in [
        (2, IntakeFailure::Hdr),
        (3, IntakeFailure::Hdr),
        (4, IntakeFailure::Pixels),
        (2, IntakeFailure::Decode),
    ] {
        store
            .record_refusal(
                FileObservation {
                    id: CaptureId::from_sha256([byte; 32]),
                    ..file
                },
                reason,
            )
            .unwrap();
    }
    let hdr = Refusal::Failed(IntakeFailure::Hdr);
    let pixels = Refusal::Failed(IntakeFailure::Pixels);
    assert_eq!(
        store.refusal_counts().unwrap(),
        [(hdr, 2), (pixels, 1)].into()
    );
    drop(store);
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    store.recover_interrupted_decodes().unwrap();
    assert_eq!(
        store.refusal_counts().unwrap(),
        [(Refusal::Interrupted, 1), (hdr, 2), (pixels, 1)].into()
    );
    let entry = store.processed_file(file.id).unwrap().unwrap();
    let attempt = store.reserve_retry(&entry).unwrap().unwrap();
    store.fail_decode(attempt, IntakeFailure::Pixels).unwrap();
    assert_eq!(
        store.refusal_counts().unwrap(),
        [(hdr, 2), (pixels, 2)].into()
    );
}
