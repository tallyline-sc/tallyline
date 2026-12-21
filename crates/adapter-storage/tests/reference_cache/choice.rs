// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable channel selection for an imported screenshot.

use super::TestDirectory;
use std::path::Path;
use std::time::UNIX_EPOCH;
use tallyline_adapter_storage::api::model::{DecodeClaim, FileObservation, ProcessingState};
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSource, EnvironmentSource, FileArrival, FolderEvidence,
    FrozenAssignment, ImportedCapture, PendingReason,
};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, UexEnvironment};

fn with_conflict(
    check: impl FnOnce(&Path, SqliteReferenceCache, ImportedCapture) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let area = TestDirectory::new().map_err(StorageError::Filesystem)?;
    let database = area.0.join("application.db");
    let mut store = SqliteReferenceCache::open(&database)?;
    let file = FileObservation {
        id: CaptureId::from_sha256([3; 32]),
        path: &area.0.join("private.png"),
        size: 23,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_seconds(100),
    };
    let time = CaptureTime::from_resolution(
        None,
        Timestamp::from_millis(4_567),
        FileArrival::Imported,
        Default::default(),
    );
    let image = ImportedCapture::from_folder(
        CaptureOrigin { id: file.id, time },
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            observed_at_capture: Some(GameEnvironment::Ptu),
            ..Default::default()
        },
        &Default::default(),
    );
    let DecodeClaim::Acquired(permit) = store.reserve_decode(file)? else {
        return Err(StorageError::InvalidCache);
    };
    store.commit_capture(permit, image)?;
    check(&database, store, image)
}

fn user_choice(origin: CaptureOrigin) -> Result<ImportedCapture, StorageError> {
    ImportedCapture::reconstitute(
        origin,
        FrozenAssignment::Bound {
            channel: GameEnvironment::Ptu,
            environment: UexEnvironment::Live,
            source: EnvironmentSource::User,
        },
    )
    .ok_or(StorageError::InvalidCache)
}

fn assert_restored(database: &Path, image: ImportedCapture) -> Result<(), StorageError> {
    let mut store = SqliteReferenceCache::open(database)?;
    let mut entries = Vec::new();
    store.restore_captures(|saved| {
        entries.push((saved.origin(), saved.assignment()));
        Ok(())
    })?;
    assert_eq!(entries, [(image.origin(), image.assignment())]);
    Ok(())
}

#[test]
fn a_user_choice_survives_reopening_with_the_original_observation_and_capture_time()
-> Result<(), StorageError> {
    self::with_conflict(|database, mut store, pending| {
        let id = pending.origin().id;
        assert!(store.review_source(id)?.is_none());
        let before = store
            .processed_file(id)
            .expect("read source")
            .expect("file");
        let chosen = self::user_choice(pending.origin())?;
        store.assign_capture(pending, chosen).expect("save choice");
        let after = store
            .processed_file(id)
            .expect("read source")
            .expect("file");
        let source = store.review_source(id)?.expect("bound queue capture");
        assert_eq!(source.observation(), before.observation());
        assert_eq!(after.observation(), before.observation());
        assert_eq!(after.state(), ProcessingState::Imported);
        drop(store);
        self::assert_restored(database, chosen)
    })
}

#[test]
fn a_second_connection_cannot_replace_the_first_choice_or_replay_a_stale_request()
-> Result<(), StorageError> {
    self::with_conflict(|database, mut first, pending| {
        let mut second = SqliteReferenceCache::open(database).expect("second connection");
        let chosen = self::user_choice(pending.origin())?;
        let other = ImportedCapture::reconstitute(
            pending.origin(),
            FrozenAssignment::Bound {
                channel: GameEnvironment::Live,
                environment: UexEnvironment::Live,
                source: EnvironmentSource::User,
            },
        )
        .expect("alternative channel choice");
        first.assign_capture(pending, chosen).expect("first choice");
        drop(first);
        for expected in [pending, chosen] {
            assert!(matches!(
                second.assign_capture(expected, other),
                Err(StorageError::InvalidCache)
            ));
        }
        drop(second);
        self::assert_restored(database, chosen)
    })
}

#[test]
fn a_choice_cannot_change_or_misrepresent_the_original_hash_time_source_or_certainty()
-> Result<(), StorageError> {
    self::with_conflict(|database, mut store, pending| {
        let origin = pending.origin();
        let at = origin.time.timestamp();
        let at_time = |source, instant| CaptureOrigin {
            id: origin.id,
            time: CaptureTime::reconstitute(source, instant).expect("file time"),
        };
        for different in [
            CaptureOrigin {
                id: CaptureId::from_sha256([4; 32]),
                ..origin
            },
            at_time(CaptureTimeSource::FileName, origin.time.instant()),
            at_time(CaptureTimeSource::FileMtime, CaptureInstant::Certain(at)),
            at_time(
                CaptureTimeSource::FileMtime,
                CaptureInstant::Uncertain(Timestamp::from_millis(4_568)),
            ),
        ] {
            let chosen = self::user_choice(different)?;
            let stale = ImportedCapture::reconstitute(different, pending.assignment())
                .expect("alternative origin");
            for expected in [pending, stale] {
                assert!(matches!(
                    store.assign_capture(expected, chosen),
                    Err(StorageError::InvalidCache)
                ));
            }
        }
        drop(store);
        self::assert_restored(database, pending)
    })
}

#[test]
fn a_conflict_requires_the_matching_channel_pair_and_an_explicit_user_choice()
-> Result<(), StorageError> {
    self::with_conflict(|database, mut store, pending| {
        let origin = pending.origin();
        let alternative = |decision| {
            ImportedCapture::reconstitute(origin, decision).expect("alternative decision")
        };
        let stale = alternative(FrozenAssignment::Pending(PendingReason::Conflict {
            folder: GameEnvironment::Live,
            observed: GameEnvironment::Eptu,
        }));
        assert!(matches!(
            store.assign_capture(stale, self::user_choice(origin)?),
            Err(StorageError::InvalidCache)
        ));
        let automatic = |source| {
            alternative(FrozenAssignment::Bound {
                channel: GameEnvironment::Live,
                environment: UexEnvironment::Live,
                source,
            })
        };
        for invalid in [
            pending,
            automatic(EnvironmentSource::Path),
            automatic(EnvironmentSource::Fixed),
        ] {
            assert!(matches!(
                store.assign_capture(pending, invalid),
                Err(StorageError::InvalidCache)
            ));
        }
        drop(store);
        self::assert_restored(database, pending)
    })
}

#[test]
fn a_queue_entry_without_an_imported_file_cannot_be_assigned() -> Result<(), StorageError> {
    self::with_conflict(|database, mut store, pending| {
        let writer = rusqlite::Connection::open(database).expect("fixture connection");
        writer
            .execute("UPDATE processed_files SET state='interrupted'", [])
            .expect("interrupt the registration");
        assert!(matches!(
            store.assign_capture(pending, self::user_choice(pending.origin())?),
            Err(StorageError::InvalidCache)
        ));
        writer
            .execute("UPDATE processed_files SET state='imported'", [])
            .expect("repair the registration");
        drop(writer);
        drop(store);
        self::assert_restored(database, pending)
    })
}

#[test]
fn a_failed_write_leaves_the_original_conflict_pending() -> Result<(), StorageError> {
    self::with_conflict(|database, mut store, pending| {
        rusqlite::Connection::open(database)
            .expect("fixture connection")
            .execute_batch(
                "CREATE TRIGGER refuse_choice AFTER UPDATE ON capture_queue
                 BEGIN SELECT RAISE(FAIL,'refuse choice'); END;",
            )
            .expect("simulate a failed write");
        assert!(matches!(
            store.assign_capture(pending, self::user_choice(pending.origin())?),
            Err(StorageError::Database(_))
        ));
        drop(store);
        self::assert_restored(database, pending)
    })
}

#[test]
fn confirming_the_shown_time_keeps_milliseconds_and_prevents_stale_changes()
-> Result<(), StorageError> {
    self::with_conflict(|database, mut first, pending| {
        let mut second = SqliteReferenceCache::open(database)?;
        let at = pending.origin().time.timestamp();
        let now = Timestamp::from_seconds(5);
        assert!(first.confirm_capture_time(pending, at, now).is_err());
        let chosen = self::user_choice(pending.origin())?;
        first.assign_capture(pending, chosen)?;
        let earlier = Timestamp::from_millis(4_566);
        assert!(first.confirm_capture_time(chosen, at, earlier).is_err());
        assert!(first.confirm_capture_time(chosen, now, now).is_err());
        first.confirm_capture_time(chosen, at, now)?;
        let confirmed = chosen.confirm_time(at).ok_or(StorageError::InvalidCache)?;
        assert_eq!(confirmed.origin().time.source(), CaptureTimeSource::User);
        assert_eq!(
            confirmed.origin().time.instant(),
            CaptureInstant::Certain(at)
        );
        assert_eq!(confirmed.assignment(), chosen.assignment());
        assert!(matches!(
            second.confirm_capture_time(chosen, earlier, now),
            Err(StorageError::InvalidCache)
        ));
        assert!(
            second
                .confirm_capture_time(confirmed, earlier, now)
                .is_err()
        );
        drop((first, second));
        self::assert_restored(database, confirmed)
    })
}
