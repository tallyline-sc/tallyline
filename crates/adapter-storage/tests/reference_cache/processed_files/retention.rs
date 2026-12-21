// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Expiry depends on the registration anniversary and confirmed absence.

use super::{IMAGE, TestDirectory};
use std::time::UNIX_EPOCH;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::{
    FileObservation, IntakeFailure, OriginalPresence, RegisterRetention,
};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

#[test]
fn the_utc_anniversary_includes_the_leap_day_and_preserves_milliseconds() {
    let area = TestDirectory::new().unwrap();
    let mut store = SqliteReferenceCache::open(area.0.join("application.db")).unwrap();
    let original = area.0.join("private.png");
    let file = FileObservation {
        id: IMAGE,
        path: &original,
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_millis(1_672_531_200_123),
    };
    store.record_refusal(file, IntakeFailure::Decode).unwrap();
    let leap = FileObservation {
        id: CaptureId::from_sha256([0; 32]),
        observed: Timestamp::from_millis(1_704_067_200_123),
        ..file
    };
    store.record_refusal(leap, IntakeFailure::Memory).unwrap();
    let mut probe = Vec::new();
    let mut prune = |millis, retention| {
        store.prune_processed_files(
            Timestamp::from_millis(millis),
            retention,
            || false,
            |entry| {
                assert_eq!(entry.path, original);
                probe.push(entry.id);
                OriginalPresence::Missing
            },
        )
    };
    assert!(RegisterRetention::try_from(0).is_err());
    assert_eq!(prune(0, RegisterRetention::default()).unwrap(), 0);
    assert_eq!(
        prune(1_704_067_200_122, RegisterRetention::default()).unwrap(),
        0
    );
    assert_eq!(
        prune(1_704_067_200_123, RegisterRetention::default()).unwrap(),
        1
    );
    assert_eq!(
        prune(1_735_689_600_122, RegisterRetention::default()).unwrap(),
        0
    );
    assert_eq!(
        prune(1_735_689_600_123, RegisterRetention::try_from(2).unwrap()).unwrap(),
        0
    );
    assert_eq!(
        prune(1_735_689_600_123, RegisterRetention::default()).unwrap(),
        1
    );
    assert_eq!(probe, [IMAGE, leap.id]);
    assert!(store.processed_file(IMAGE).unwrap().is_none());
    assert!(store.processed_file(leap.id).unwrap().is_none());
}

#[test]
fn expiry_can_stop_between_pages_even_if_the_first_page_contains_only_active_decodes() {
    let area = TestDirectory::new().unwrap();
    let mut store = SqliteReferenceCache::open(area.0.join("application.db")).unwrap();
    let original = area.0.join("private.png");
    let file = FileObservation {
        id: IMAGE,
        path: &original,
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1),
    };
    for index in 0..64 {
        store
            .reserve_decode(FileObservation {
                id: CaptureId::from_sha256([index; 32]),
                ..file
            })
            .unwrap();
    }
    let final_id = CaptureId::from_sha256([255; 32]);
    store
        .record_refusal(
            FileObservation {
                id: final_id,
                ..file
            },
            IntakeFailure::Decode,
        )
        .unwrap();
    let mut checks = 0;
    let now = Timestamp::from_seconds(50_000_000);
    let count = store
        .prune_processed_files(
            now,
            RegisterRetention::default(),
            || {
                checks += 1;
                checks > 1
            },
            |_| panic!("active or cancelled"),
        )
        .unwrap();
    assert_eq!(count, 0);
    assert!(checks > 1);
    assert!(store.processed_file(final_id).unwrap().is_some());
    let count = store
        .prune_processed_files(
            now,
            RegisterRetention::default(),
            || false,
            |entry| {
                assert_eq!(entry.id, final_id);
                OriginalPresence::Missing
            },
        )
        .unwrap();
    assert_eq!(count, 1);
    assert!(store.processed_file(IMAGE).unwrap().is_some());
}

#[test]
fn an_expiry_probe_may_be_cancelled_or_lose_to_a_concurrent_retry() {
    use std::cell::Cell;

    let area = TestDirectory::new().unwrap();
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    let mut other = SqliteReferenceCache::open(&database).unwrap();
    let file = FileObservation {
        id: IMAGE,
        path: &area.0.join("private.png"),
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1),
    };
    store.record_refusal(file, IntakeFailure::Decode).unwrap();
    let selected = store.processed_file(IMAGE).unwrap().unwrap();
    let now = Timestamp::from_seconds(50_000_000);
    let stopped = Cell::new(false);
    let removed = store
        .prune_processed_files(
            now,
            RegisterRetention::default(),
            || stopped.get(),
            |_| {
                stopped.set(true);
                OriginalPresence::Missing
            },
        )
        .unwrap();
    assert!(stopped.get());
    assert_eq!(removed, 0);
    let mut permit = None;
    let removed = store
        .prune_processed_files(
            now,
            RegisterRetention::default(),
            || false,
            |_| {
                permit = other.reserve_retry(&selected).unwrap();
                OriginalPresence::Missing
            },
        )
        .unwrap();
    assert_eq!(removed, 0);
    other.release_decode(permit.unwrap()).unwrap();
    assert_eq!(
        store.processed_file(IMAGE).unwrap().unwrap().observation(),
        file
    );
}

#[test]
fn presence_or_uncertainty_protects_the_record_even_after_a_leap_day_anniversary() {
    let area = TestDirectory::new().unwrap();
    let mut store = SqliteReferenceCache::open(area.0.join("application.db")).unwrap();
    let file = FileObservation {
        id: IMAGE,
        path: &area.0.join("private.png"),
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(1_709_164_800),
    };
    store.record_refusal(file, IntakeFailure::Decode).unwrap();
    assert_eq!(
        store
            .prune_processed_files(
                Timestamp::from_seconds(1_740_787_199),
                RegisterRetention::default(),
                || false,
                |_| panic!("before March")
            )
            .unwrap(),
        0
    );
    let now = Timestamp::from_seconds(1_740_787_200);
    for presence in [OriginalPresence::Present, OriginalPresence::Unknown] {
        assert_eq!(
            store
                .prune_processed_files(now, RegisterRetention::default(), || false, |_| presence)
                .unwrap(),
            0
        );
        assert!(store.processed_file(IMAGE).unwrap().is_some());
    }
    assert_eq!(
        store
            .prune_processed_files(
                now,
                RegisterRetention::default(),
                || false,
                |_| OriginalPresence::Missing
            )
            .unwrap(),
        1
    );
}
