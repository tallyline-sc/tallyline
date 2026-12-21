// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cross-connection admission of screenshot contents.

#[path = "processed_files/retention.rs"]
mod retention;

use super::TestDirectory;
use std::time::{Duration, UNIX_EPOCH};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::{DecodeClaim, FileObservation, ProcessingState};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

const IMAGE: CaptureId = CaptureId::from_sha256([7; 32]);

#[test]
fn two_connections_reserve_one_digest_and_keep_only_the_first_observation() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("application.db");
    let mut first = SqliteReferenceCache::open(&path).unwrap();
    let mut second = SqliteReferenceCache::open(&path).unwrap();
    let original = directory.0.join("private-original.png");
    let copy = directory.0.join("other-private-name.png");
    let file = FileObservation {
        id: IMAGE,
        path: &original,
        size: 345,
        modified: UNIX_EPOCH + Duration::new(1_234, 123_456_700),
        observed: Timestamp::from_millis(8_765_432),
    };
    assert!(first.processed_file(IMAGE).unwrap().is_none());
    assert!(matches!(
        first.reserve_decode(file).unwrap(),
        DecodeClaim::Acquired(_)
    ));
    assert!(matches!(
        second
            .reserve_decode(FileObservation {
                path: &copy,
                modified: UNIX_EPOCH,
                observed: Timestamp::from_seconds(99_999),
                ..file
            })
            .unwrap(),
        DecodeClaim::Occupied(ProcessingState::Decoding)
    ));
    drop(first);
    drop(second);
    let reopened = SqliteReferenceCache::open(&path).unwrap();
    let entry = reopened.processed_file(IMAGE).unwrap().unwrap();
    assert_eq!(entry.state(), ProcessingState::Decoding);
    assert_eq!(entry.observation(), file);
    for debug in [format!("{entry:?}"), format!("{file:?}")] {
        assert!(!debug.contains("private-original"));
    }
}

#[test]
fn refusal_and_release_require_the_exact_reservation_and_never_replace_a_first_failure() {
    use tallyline_adapter_storage::api::model::IntakeFailure;

    let directory = TestDirectory::new().unwrap();
    let mut store = SqliteReferenceCache::open(directory.0.join("application.db")).unwrap();
    let mut unrelated = SqliteReferenceCache::open(directory.0.join("other.db")).unwrap();
    let path = directory.0.join("private.png");
    let file = FileObservation {
        id: IMAGE,
        path: &path,
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(100),
    };
    let DecodeClaim::Acquired(first) = store.reserve_decode(file).unwrap() else {
        panic!("missing first permit");
    };
    let DecodeClaim::Acquired(foreign) = unrelated.reserve_decode(file).unwrap() else {
        panic!("missing foreign permit");
    };
    assert!(store.release_decode(foreign).is_err());
    assert_eq!(
        store.record_refusal(file, IntakeFailure::Header).unwrap(),
        Some(ProcessingState::Decoding)
    );
    store.release_decode(first).unwrap();
    assert!(store.processed_file(IMAGE).unwrap().is_none());
    let DecodeClaim::Acquired(second) = store.reserve_decode(file).unwrap() else {
        panic!("missing replacement");
    };
    store.fail_decode(second, IntakeFailure::Decode).unwrap();
    let copy = directory.0.join("private-copy.png");
    assert_eq!(
        store
            .record_refusal(
                FileObservation {
                    path: &copy,
                    ..file
                },
                IntakeFailure::Header
            )
            .unwrap(),
        Some(ProcessingState::Failed(IntakeFailure::Decode))
    );
    let entry = store.processed_file(IMAGE).unwrap().unwrap();
    assert_eq!(entry.observation(), file);
    let other = FileObservation {
        id: CaptureId::from_sha256([11; 32]),
        path: &copy,
        ..file
    };
    assert_eq!(
        store.record_refusal(other, IntakeFailure::Format).unwrap(),
        None
    );
    assert!(matches!(
        store.reserve_decode(other).unwrap(),
        DecodeClaim::Occupied(ProcessingState::Failed(IntakeFailure::Format))
    ));
    let DecodeClaim::Acquired(stale) = unrelated.reserve_decode(other).unwrap() else {
        panic!("missing interrupted permit");
    };
    unrelated.recover_interrupted_decodes().unwrap();
    assert!(unrelated.fail_decode(stale, IntakeFailure::Decode).is_err());
    assert_eq!(
        unrelated.processed_file(other.id).unwrap().unwrap().state(),
        ProcessingState::Interrupted
    );
}

#[test]
fn native_paths_survive_reopening_without_replacement_characters() {
    use std::ffi::OsString;
    #[cfg(unix)]
    use std::os::unix::ffi::OsStringExt;
    #[cfg(windows)]
    use std::os::windows::ffi::OsStringExt;
    #[cfg(windows)]
    let name = OsString::from_wide(&[0xD800]);
    #[cfg(unix)]
    let name = OsString::from_vec(vec![0xFF]);

    let area = TestDirectory::new().unwrap();
    let path = area.0.join(name);
    assert!(path.to_str().is_none());
    let database = area.0.join("path.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let observation = FileObservation {
        id: IMAGE,
        path: &path,
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1),
    };
    assert!(matches!(
        store.reserve_decode(observation),
        Ok(DecodeClaim::Acquired(_))
    ));
    drop(store);
    let reopened = SqliteReferenceCache::open(database).unwrap();
    assert_eq!(
        reopened
            .processed_file(IMAGE)
            .unwrap()
            .unwrap()
            .observation(),
        observation
    );
}

#[test]
fn a_cancelled_explicit_retry_restores_the_original_failure_and_excludes_other_decoders() {
    use tallyline_adapter_storage::api::model::IntakeFailure;

    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let mut other = SqliteReferenceCache::open(&database).unwrap();
    let original = area.0.join("private.png");
    let file = FileObservation {
        id: IMAGE,
        path: &original,
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(99),
    };
    store.record_refusal(file, IntakeFailure::Memory).unwrap();
    let selected = store.processed_file(IMAGE).unwrap().unwrap();
    let permit = store.reserve_retry(&selected).unwrap().unwrap();
    assert!(other.reserve_retry(&selected).unwrap().is_none());
    assert!(matches!(
        other.reserve_decode(file).unwrap(),
        DecodeClaim::Occupied(ProcessingState::Decoding)
    ));
    store.release_decode(permit).unwrap();
    let restored = other.processed_file(IMAGE).unwrap().unwrap();
    assert_eq!(restored.observation(), file);
    assert_eq!(
        restored.state(),
        ProcessingState::Failed(IntakeFailure::Memory)
    );
    let permit = other.reserve_retry(&restored).unwrap().unwrap();
    other.fail_decode(permit, IntakeFailure::Decode).unwrap();
    assert!(store.reserve_retry(&selected).unwrap().is_none());
    assert!(matches!(
        store.reserve_decode(file).unwrap(),
        DecodeClaim::Occupied(ProcessingState::Failed(IntakeFailure::Decode))
    ));
}

#[test]
fn retry_review_pages_skip_queue_owners_and_live_permits_on_another_connection() {
    use rusqlite::Connection;
    use tallyline_adapter_storage::api::model::{IntakeFailure, Refusal};

    let directory = TestDirectory::new().unwrap();
    let database = directory.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let reader = SqliteReferenceCache::reopen(&database).unwrap();
    let original = directory.0.join("private.png");
    let ids = [0, 1, 2, 255].map(|byte| CaptureId::from_sha256([byte; 32]));
    let [first, queued, pending, last] = ids;
    for id in ids {
        let file = FileObservation {
            id,
            path: &original,
            size: 23,
            modified: UNIX_EPOCH,
            observed: Timestamp::from_seconds(99),
        };
        store.record_refusal(file, IntakeFailure::Decode).unwrap();
    }
    let connection = Connection::open(&database).unwrap();
    connection
        .execute(
            "INSERT INTO capture_queue(position,digest,payload) VALUES(1,?1,'{}')",
            [queued.as_sha256()],
        )
        .unwrap();
    let (selected, reason) = reader.retry_candidate(pending).unwrap().unwrap();
    assert_eq!(reason, Refusal::Failed(IntakeFailure::Decode));
    let permit = store.reserve_retry(&selected).unwrap().unwrap();
    assert!(reader.retry_candidate(pending).unwrap().is_none());
    assert!(reader.retry_candidate(queued).unwrap().is_none());
    let next = |after| {
        reader
            .next_refusal(after)
            .unwrap()
            .map(|(entry, _)| entry.observation().id)
    };
    assert_eq!(next(None), Some(first));
    assert_eq!(next(Some(first)), Some(last));
    assert_eq!(next(Some(last)), None);
    store.release_decode(permit).unwrap();
    assert_eq!(next(Some(first)), Some(pending));
}
