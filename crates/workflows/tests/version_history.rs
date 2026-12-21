// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture dating from successful UEX game-version refreshes.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "version_history/capture_queue.rs"]
mod capture_queue;

use std::error::Error;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{CaptureInstant, GameVersion, VersionAtCapture};
use tallyline_reference_data::api::ReferenceApplication;
use tallyline_reference_data::api::model::{
    Endpoint, EndpointData, GameVersions, ReferenceDataRefreshed,
};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};
use tallyline_workflows::api;

fn refresh(millis: u64, live: &str, ptu: Option<&str>) -> ReferenceDataRefreshed {
    ReferenceDataRefreshed {
        endpoint: Endpoint::GameVersions,
        fetched_at: Timestamp::from_millis(millis),
        game_versions: Some(GameVersions {
            live: live.to_owned(),
            ptu: ptu.map(str::to_owned),
        }),
    }
}

fn at(millis: u64) -> CaptureInstant {
    CaptureInstant::Certain(Timestamp::from_millis(millis))
}

#[test]
fn r_cap_3b_q_ocr__a_successful_fetch_separates_waiting_from_an_unpublished_ptu() {
    let old = GameVersion::new("4.9").expect("published label");
    let mut history = GameVersionHistory::default();
    let live = UexEnvironment::Live;
    let ptu = UexEnvironment::Ptu;
    assert_eq!(history.at_capture(live, at(10)), None);
    let unrelated = ReferenceDataRefreshed {
        endpoint: Endpoint::Commodities,
        fetched_at: Timestamp::from_millis(10),
        game_versions: None,
    };
    api::observe_game_versions(&mut history, &unrelated).expect("other refreshes are ignored");
    assert_eq!(history.at_capture(ptu, at(10)), None);

    api::observe_game_versions(&mut history, &refresh(20, "4.9", None))
        .expect("one fetch covers both environments");
    assert_eq!(
        history.at_capture(ptu, at(20)),
        Some(VersionAtCapture::Unknown)
    );
    assert_eq!(
        history.at_capture(live, at(20)),
        Some(VersionAtCapture::Certain(old))
    );
    assert_eq!(
        history.at_capture(live, at(10)),
        Some(VersionAtCapture::Uncertain {
            version: old,
            alternative: None
        })
    );
    assert_eq!(
        history.at_capture(live, at(21)),
        Some(VersionAtCapture::Provisional(old))
    );
}

#[test]
fn r_cap_3b_q_ocr__coincident_conflicts_and_clock_regressions_never_replace_either_version() {
    let patch = GameVersion::new("4.10.2").expect("published label");
    let test_version = GameVersion::new("3.24.2a").expect("published label");
    let mut history = GameVersionHistory::default();
    let original = refresh(200, "4.10.2", Some("3.24.2a"));
    api::observe_game_versions(&mut history, &original).expect("first pair");
    api::observe_game_versions(&mut history, &original).expect("idempotent delivery");
    for event in [
        refresh(199, "4.9", Some("3.24.2a")),
        refresh(200, "4.9", Some("3.24.2a")),
        refresh(200, "4.10.2", None),
    ] {
        assert!(api::observe_game_versions(&mut history, &event).is_err());
    }
    assert_eq!(
        history.at_capture(UexEnvironment::Live, at(200)),
        Some(VersionAtCapture::Certain(patch))
    );
    assert_eq!(
        history.at_capture(UexEnvironment::Ptu, at(200)),
        Some(VersionAtCapture::Certain(test_version))
    );
}

#[test]
fn r_cap_3b_q_ocr__a_patch_gap_is_uncertain_and_a_later_rollback_cannot_bridge_it() {
    let old = GameVersion::new("4.9").expect("published label");
    let patch = GameVersion::new("4.10.2").expect("published label");
    let test_version = GameVersion::new("3.24.2a").expect("published label");
    let mut history = GameVersionHistory::default();
    let live = UexEnvironment::Live;
    api::observe_game_versions(&mut history, &refresh(100, "4.9", Some("3.24.2a")))
        .expect("first observation");
    assert_eq!(
        history.at_capture(live, at(125)),
        Some(VersionAtCapture::Provisional(old))
    );
    api::observe_game_versions(&mut history, &refresh(150, "4.9", Some("3.24.2a")))
        .expect("same version");
    for millis in [100, 125, 150] {
        assert_eq!(
            history.at_capture(live, at(millis)),
            Some(VersionAtCapture::Certain(old))
        );
    }
    assert_eq!(
        history.at_capture(live, at(151)),
        Some(VersionAtCapture::Provisional(old))
    );
    api::observe_game_versions(&mut history, &refresh(160, "4.10.2", Some("3.24.2a")))
        .expect("patch");
    assert_eq!(
        history.at_capture(live, at(151)),
        Some(VersionAtCapture::Uncertain {
            version: old,
            alternative: Some(patch)
        })
    );
    api::observe_game_versions(&mut history, &refresh(180, "4.9", Some("3.24.2a")))
        .expect("rollback");
    for (millis, expected) in [
        (150, VersionAtCapture::Certain(old)),
        (
            159,
            VersionAtCapture::Uncertain {
                version: old,
                alternative: Some(patch),
            },
        ),
        (160, VersionAtCapture::Certain(patch)),
        (
            179,
            VersionAtCapture::Uncertain {
                version: patch,
                alternative: Some(old),
            },
        ),
        (180, VersionAtCapture::Certain(old)),
    ] {
        assert_eq!(history.at_capture(live, at(millis)), Some(expected));
    }
    for millis in [120, 180, 181] {
        let instant = CaptureInstant::Uncertain(Timestamp::from_millis(millis));
        assert_eq!(
            history.at_capture(live, instant),
            Some(VersionAtCapture::Uncertain {
                version: old,
                alternative: None
            })
        );
    }
    assert_eq!(
        history.at_capture(UexEnvironment::Ptu, at(155)),
        Some(VersionAtCapture::Certain(test_version))
    );
}

#[test]
fn r_cap_3b_q_ocr__a_missing_test_version_interrupts_evidence_even_when_the_label_returns() {
    let initial = GameVersion::new("A").expect("published label");
    let mut history = GameVersionHistory::default();
    for (millis, ptu) in [
        (100, Some("A")),
        (200, None),
        (210, Some("  ")),
        (300, Some("A")),
    ] {
        api::observe_game_versions(&mut history, &refresh(millis, "4.9", ptu))
            .expect("valid observation");
    }
    let ptu = UexEnvironment::Ptu;
    assert_eq!(
        history.at_capture(ptu, at(150)),
        Some(VersionAtCapture::Uncertain {
            version: initial,
            alternative: None
        })
    );
    for millis in [200, 201, 210, 299] {
        assert_eq!(
            history.at_capture(ptu, at(millis)),
            Some(VersionAtCapture::Uncertain {
                version: initial,
                alternative: None
            })
        );
    }
    assert_eq!(
        history.at_capture(ptu, at(300)),
        Some(VersionAtCapture::Certain(initial))
    );
}

#[test]
fn r_cap_3b_q_ocr__a_mismatched_refresh_cannot_seed_or_extend_version_history() {
    let mut history = GameVersionHistory::default();
    let mut event = refresh(100, "4.9", Some("3.24.2a"));
    event.endpoint = Endpoint::Parameters;
    assert!(api::observe_game_versions(&mut history, &event).is_err());
    event.endpoint = Endpoint::GameVersions;
    event.game_versions = None;
    assert!(api::observe_game_versions(&mut history, &event).is_err());
    assert_eq!(history.at_capture(UexEnvironment::Live, at(100)), None);
}

#[test]
fn r_cap_3b_q_ocr__version_order_requires_disjoint_observations_in_the_same_environment() {
    let mut history = GameVersionHistory::default();
    let live = UexEnvironment::Live;
    let ptu = UexEnvironment::Ptu;
    let original = GameVersion::new("4.9").expect("initial version");
    let patch = GameVersion::new("4.10.2").expect("next version");
    let test = GameVersion::new("3.24.2a").expect("test channel version");
    assert!(!history.observed_before(live, original, patch));
    for event in [
        refresh(100, "4.9", Some("4.10.2")),
        refresh(120, "4.9", Some("3.24.2a")),
        refresh(140, "4.10.2", Some("3.24.2a")),
    ] {
        api::observe_game_versions(&mut history, &event).expect("ordered observations");
    }
    assert!(history.observed_before(live, original, patch));
    assert!(history.observed_before(ptu, patch, test));
    assert!(!history.observed_before(live, patch, test));
    assert!(!history.observed_before(live, test, patch));
    assert!(!history.observed_before(live, patch, original));
    assert!(!history.observed_before(live, original, original));
    api::observe_game_versions(&mut history, &refresh(150, "4.9", None))
        .expect("production rollback");
    assert!(!history.observed_before(live, original, patch));
    assert!(!history.observed_before(live, patch, original));
}

struct FetchClock(Timestamp);

impl Clock for FetchClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[test]
fn r_cap_3b_q_ocr__a_reopened_sqlite_cache_and_failed_refresh_supply_no_new_observation()
-> Result<(), Box<dyn Error>> {
    let patch = GameVersion::new("4.10.2").expect("published label");
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let path = dir.path().join("reference.sqlite");
    let mut history = GameVersionHistory::default();
    let live = UexEnvironment::Live;
    let data = EndpointData::GameVersions(GameVersions {
        live: "4.10.2".to_owned(),
        ptu: Some("3.24.2a".to_owned()),
    });
    let application = |millis| -> Result<_, Box<dyn Error>> {
        let cache = SqliteReferenceCache::open(&path)?;
        Ok(ReferenceApplication::load(
            cache,
            FetchClock(Timestamp::from_millis(millis)),
        )?)
    };
    let event = application(100)?.refreshed(data.clone())?;
    api::observe_game_versions(&mut history, &event).expect("committed observation");
    let mut reopened = application(200)?;
    assert_eq!(reopened.game_versions(), event.game_versions.as_ref());
    reopened.refresh_failed(Endpoint::GameVersions);
    assert_eq!(
        history.at_capture(live, at(150)),
        Some(VersionAtCapture::Provisional(patch))
    );
    let event = reopened.refreshed(data)?;
    api::observe_game_versions(&mut history, &event).expect("confirmed after the new fetch");
    assert_eq!(
        history.at_capture(live, at(150)),
        Some(VersionAtCapture::Certain(patch))
    );
    Ok(())
}

#[test]
fn r_cap_3b_q_ocr__the_first_test_version_turns_waiting_evidence_into_a_review_candidate() {
    let test_version = GameVersion::new("3.24.2a").expect("published label");
    let mut history = GameVersionHistory::default();
    let ptu = UexEnvironment::Ptu;
    api::observe_game_versions(&mut history, &refresh(100, "4.9", None))
        .expect("PTU not published");
    assert_eq!(
        history.at_capture(ptu, at(125)),
        Some(VersionAtCapture::Unknown)
    );
    api::observe_game_versions(&mut history, &refresh(200, "4.9", Some("3.24.2a")))
        .expect("first PTU observation");
    for millis in [99, 100, 125, 199] {
        assert_eq!(
            history.at_capture(ptu, at(millis)),
            Some(VersionAtCapture::Uncertain {
                version: test_version,
                alternative: None
            })
        );
    }
}

#[test]
fn r_cap_3b_q_ocr__a_gap_offers_only_the_two_adjacent_labels_even_after_another_patch() {
    let next = GameVersion::new("B").expect("published label");
    let mut history = GameVersionHistory::default();
    for (time, label) in [(100, "A"), (200, "B"), (300, "C")] {
        api::observe_game_versions(&mut history, &refresh(time, label, None))
            .expect("successive patch");
    }
    let live = UexEnvironment::Live;
    let gap = history
        .at_capture(live, at(125))
        .expect("observed versions");
    assert_eq!(gap.alternative(), Some(next));
    for instant in [at(90), at(100), at(200), at(310)] {
        let version = history
            .at_capture(live, instant)
            .expect("observed versions");
        assert_eq!(version.alternative(), None);
    }
}

#[test]
fn r_cap_3b_q_ocr__game_versions_preserve_nonblank_uex_labels_verbatim() {
    for label in ["", "  ", "\t\n"] {
        assert!(GameVersion::new(label).is_err());
    }
    let raw = " 4.10.2a+PTU ";
    assert_eq!(
        GameVersion::new(raw).expect("published label").as_str(),
        raw
    );
}

#[test]
fn an_offline_restart_restores_observations_without_extending_them_from_the_cache()
-> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let path = dir.path().join("offline.sqlite");
    for (millis, live, ptu) in [
        (100, "4.9", Some("test")),
        (200, "4.9", Some("test")),
        (300, "4.9", None),
        (400, "4.10", None),
        (410, "4.10", None),
    ] {
        let cache = SqliteReferenceCache::open(&path)?;
        let mut application =
            ReferenceApplication::load(cache, FetchClock(Timestamp::from_millis(millis)))?;
        application.refreshed(EndpointData::GameVersions(GameVersions {
            live: live.to_owned(),
            ptu: ptu.map(str::to_owned),
        }))?;
    }
    let mut offline = ReferenceApplication::load(
        SqliteReferenceCache::open(&path)?,
        FetchClock(Timestamp::from_millis(600)),
    )?;
    offline.refresh_failed(Endpoint::GameVersions);
    let mut history = GameVersionHistory::default();
    SqliteReferenceCache::open(&path)?.restore_version_observations(|event| {
        api::observe_game_versions(&mut history, &event)
            .map_err(|_| std::io::Error::other("invalid run"))
    })?;
    let old = GameVersion::new("4.9").unwrap();
    let next = GameVersion::new("4.10").unwrap();
    let live = UexEnvironment::Live;
    let ptu = UexEnvironment::Ptu;
    assert_eq!(
        history.at_capture(live, at(250)),
        Some(VersionAtCapture::Certain(old))
    );
    assert_eq!(
        history.at_capture(live, at(350)),
        Some(VersionAtCapture::Uncertain {
            version: old,
            alternative: Some(next)
        })
    );
    assert_eq!(
        history.at_capture(live, at(405)),
        Some(VersionAtCapture::Certain(next))
    );
    assert_eq!(
        history.at_capture(live, at(500)),
        Some(VersionAtCapture::Provisional(next))
    );
    assert_eq!(
        history.at_capture(ptu, at(150)),
        Some(VersionAtCapture::Certain(GameVersion::new("test").unwrap()))
    );
    assert_eq!(
        history.at_capture(ptu, at(350)),
        Some(VersionAtCapture::Unknown)
    );
    Ok(())
}
