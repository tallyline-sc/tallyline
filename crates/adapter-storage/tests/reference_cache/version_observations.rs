// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version evidence and public cache writes share a transaction.

use super::TestDirectory;
use rusqlite::Connection;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, GameVersions, RefreshError,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;

struct At(u64);
impl Clock for At {
    fn now(&self) -> Timestamp {
        Timestamp::from_millis(self.0)
    }
}

fn entry(time: u64, label: &str) -> CachedReference {
    CachedReference::new(
        Timestamp::from_millis(time),
        EndpointData::GameVersions(GameVersions {
            live: label.to_owned(),
            ptu: None,
        }),
    )
}

#[test]
fn replacing_a_cached_value_is_not_a_network_observation() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("versions.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    store.replace(&entry(8, "old")).unwrap();
    drop(store);
    let mut restored = SqliteReferenceCache::open(&database).unwrap();
    assert_eq!(restored.load().unwrap(), [entry(8, "old")]);
    restored
        .restore_version_observations(|_| panic!("cache used as evidence"))
        .unwrap();
}

#[test]
fn conflicting_or_failed_writes_preserve_both_projections_across_connections() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("versions.db");
    let mut first = SqliteReferenceCache::open(&database).unwrap();
    let mut second = SqliteReferenceCache::open(&database).unwrap();
    first.commit_refresh(&entry(10, "A")).unwrap();
    second.commit_refresh(&entry(10, "A")).unwrap();
    assert!(second.commit_refresh(&entry(10, "B")).is_err());
    assert!(second.commit_refresh(&entry(9, "A")).is_err());
    let control = Connection::open(&database).unwrap();
    control
        .execute_batch(
            "CREATE TRIGGER refuse_history AFTER INSERT ON version_observations
         BEGIN SELECT RAISE(FAIL,'refuse observation'); END;",
        )
        .unwrap();
    let mut application = ReferenceApplication::load(second, At(20)).unwrap();
    let limit = std::time::Duration::from_millis(9);
    assert!(application.versions_due_for_import(limit));
    assert!(matches!(
        application.refreshed(entry(20, "B").data().clone()),
        Err(RefreshError::Storage(_))
    ));
    assert!(application.versions_due_for_import(limit));
    assert_eq!(application.game_versions().unwrap().live, "A");
    assert_eq!(first.load().unwrap(), [entry(10, "A")]);
    let mut observed = Vec::new();
    first
        .restore_version_observations(|event| {
            observed.push((event.fetched_at, event.game_versions));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        observed,
        [(
            Timestamp::from_millis(10),
            Some(GameVersions {
                live: "A".to_owned(),
                ptu: None,
            })
        )]
    );
}

#[test]
fn the_import_deadline_survives_restart_without_using_a_newer_cache_replacement() {
    use std::time::Duration;

    let area = TestDirectory::new().unwrap();
    let database = area.0.join("versions.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    store.commit_refresh(&entry(10, "A")).unwrap();
    store.commit_refresh(&entry(20, "A")).unwrap();
    store.replace(&entry(40, "B")).unwrap();
    drop(store);
    let load = |at| {
        let store = SqliteReferenceCache::open(&database).unwrap();
        ReferenceApplication::load(store, At(at)).unwrap()
    };
    let limit = Duration::from_secs(30 * 60);
    assert!(!load(1_800_020).versions_due_for_import(limit));
    assert!(load(1_800_021).versions_due_for_import(limit));
}

#[test]
fn an_older_replacement_cannot_hide_a_clock_conflict_with_restored_history() {
    let area = TestDirectory::new().unwrap();
    let database = area.0.join("versions.db");
    let mut store = SqliteReferenceCache::open(&database).unwrap();
    store.commit_refresh(&entry(20, "A")).unwrap();
    store.replace(&entry(10, "older")).unwrap();
    drop(store);
    for (time, label) in [(15, "A"), (20, "B")] {
        let store = SqliteReferenceCache::open(&database).unwrap();
        let mut application = ReferenceApplication::load(store, At(time)).unwrap();
        let observation = entry(time, label).data().clone();
        assert!(matches!(
            application.refreshed(observation),
            Err(RefreshError::VersionConflict)
        ));
        assert_eq!(application.game_versions().unwrap().live, "older");
    }
}
