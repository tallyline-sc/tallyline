// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report-level version evidence for a reopened OCR worksheet.

use super::saved;
use tallyline_game::api::model::GameVersion;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::CaptureQueue;
use tallyline_workflows::api::model::{GroupVersion, OcrEarlier, OcrVersion, VersionComparison};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_cap_3b_q_ocr__the_whole_report_includes_each_capture_and_an_earlier_observation() {
    let mut draft = saved().expect("saved evidence");
    let label = GameVersion::new("4.9").expect("label");
    assert_eq!(draft.saved_version(), GroupVersion::Certain(label));
    draft.pages[1].version = OcrVersion::Provisional("4.9".into());
    assert_eq!(draft.saved_version(), GroupVersion::Provisional(label));
    draft.pages[1].version = OcrVersion::Certain("4.10".into());
    assert_eq!(draft.saved_version(), GroupVersion::Uncertain);
    draft.pages.reverse();
    assert_eq!(draft.saved_version(), GroupVersion::Uncertain);
    draft.review.earlier = Some(OcrEarlier {
        time: Timestamp::from_seconds(999),
        version: OcrVersion::Unknown,
        recorded_expired: false,
    });
    assert_eq!(draft.saved_version(), GroupVersion::Unknown);
    draft.pages[0].version = OcrVersion::Certain("4.9".into());
    draft.review.earlier = Some(OcrEarlier {
        time: Timestamp::from_seconds(999),
        version: OcrVersion::Uncertain("4.8".into(), Some("4.9".into())),
        recorded_expired: false,
    });
    assert_eq!(draft.saved_version(), GroupVersion::Uncertain);
}

#[test]
fn the_latest_observation_uses_the_frozen_target_and_leaves_the_report_intact() {
    use tallyline_reference_data::api::model::{Endpoint, GameVersions, ReferenceDataRefreshed};

    let mut queue = CaptureQueue::default();
    let mut draft = saved().expect("saved evidence");
    let refresh = |second, live: &str| ReferenceDataRefreshed {
        endpoint: Endpoint::GameVersions,
        fetched_at: Timestamp::from_seconds(second),
        game_versions: Some(GameVersions {
            live: live.into(),
            ptu: Some("4.9".into()),
        }),
    };
    assert_eq!(queue.compare_version(&draft), VersionComparison::Waiting);
    queue.observe(&refresh(1001, "4.10")).unwrap();
    let newer = GameVersion::new("4.10").unwrap();
    assert_eq!(
        queue.compare_version(&draft),
        VersionComparison::Changed(newer)
    );
    assert!(queue.observe(&refresh(1000, "4.9")).is_err());
    assert_eq!(
        queue.compare_version(&draft),
        VersionComparison::Changed(newer)
    );
    queue.observe(&refresh(1002, "4.9")).unwrap();
    assert_eq!(queue.compare_version(&draft), VersionComparison::Matches);
    draft.pages[1].version = OcrVersion::Certain("4.8".into());
    assert_eq!(queue.compare_version(&draft), VersionComparison::Unresolved);
    draft.pages[1].version = OcrVersion::Certain("4.9".into());
    queue.observe(&refresh(1003, "")).unwrap();
    assert_eq!(
        queue.compare_version(&draft),
        VersionComparison::Unpublished
    );
    assert_eq!(
        draft.saved_version(),
        GroupVersion::Certain(GameVersion::new("4.9").unwrap())
    );
}

#[test]
fn the_current_patch_must_also_be_a_candidate_at_a_report_instant() {
    use tallyline_game::api::GameVersionHistory;
    use tallyline_workflows::api::model::OcrVersionState;

    let mut draft = saved().expect("draft");
    let mut history = GameVersionHistory::default();
    let time = Timestamp::from_seconds;
    assert_eq!(draft.version_state(&history), OcrVersionState::Waiting);
    history.observe(time(1000), "4.9", Some("next")).unwrap();
    let current = GameVersion::new("4.9").unwrap();
    assert_eq!(
        draft.version_state(&history),
        OcrVersionState::Current(current)
    );
    history.observe(time(1100), "4.10", Some("4.9")).unwrap();
    let next = GameVersion::new("4.10").unwrap();
    assert_eq!(
        draft.version_state(&history),
        OcrVersionState::Obsolete(next)
    );
    draft.review.earlier = Some(OcrEarlier {
        time: time(999),
        version: OcrVersion::Uncertain("4.9".into(), None),
        recorded_expired: false,
    });
    assert_eq!(
        draft.version_state(&history),
        OcrVersionState::Obsolete(next)
    );
    history.observe(time(1200), "", Some("4.9")).unwrap();
    assert_eq!(draft.version_state(&history), OcrVersionState::Unpublished);
}

#[test]
fn an_adjacent_patch_choice_survives_restart_but_never_a_second_transition() {
    use super::At;
    use tallyline_adapter_files::api::PanelCopies;
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_reference_data::api::ReferenceDataCache;
    use tallyline_reference_data::api::model::{CachedReference, EndpointData, GameVersions};
    use tallyline_workflows::api::OcrDraftStore;
    use tallyline_workflows::api::model::{OcrDecision, OcrDraftError, OcrVersionState};

    let dir = tempfile::tempdir().expect("root");
    let path = dir.path();
    let db = path.join("test.db");
    let mut store = SqliteReferenceCache::open(&db).expect("database");
    let time = Timestamp::from_seconds;
    let publish = |store: &mut SqliteReferenceCache, second, version: &str| {
        store
            .commit_refresh(&CachedReference::new(
                time(second),
                EndpointData::GameVersions(GameVersions {
                    live: version.to_owned(),
                    ptu: Some("4.9".into()),
                }),
            ))
            .expect("publish");
    };
    let replay = |store: &SqliteReferenceCache| {
        let mut queue = CaptureQueue::default();
        store
            .restore_version_observations(|event| {
                queue
                    .observe(&event)
                    .map_err(|e| std::io::Error::other(format!("{e:?}")))
            })
            .expect("replay");
        queue
    };
    publish(&mut store, 900, "4.9");
    for seed in [1, 2] {
        super::admit(&mut store, path, seed, time(1000)).expect("import");
    }
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let sheet = super::corrected_sheet().unwrap();
    let evidence = sheet.draft_evidence().unwrap();
    let staged = evidence.stage(&mut copies).unwrap();
    let id = store.create_ocr(&staged, &copies, time(1000)).unwrap();
    let draft = store.open_ocr(id).unwrap().unwrap();
    let old = GameVersion::new("4.9").unwrap();
    assert_eq!(draft.saved_version(), GroupVersion::Provisional(old));
    publish(&mut store, 1100, "4.10");
    let queue = replay(&store);
    let OcrVersionState::Choose(candidate) = queue.version_state(&draft) else {
        panic!("a patch gap requires a choice");
    };
    let next = GameVersion::new("4.10").unwrap();
    assert_eq!(candidate.label(), next);
    let selected = candidate.into();
    let action = OcrDecision::ConfirmVersion(&selected);
    let at = At(time(1600));
    publish(&mut store, 1200, "4.10");
    let chosen = store
        .apply_ocr_decision(&draft, action, &at)
        .expect("select adjacent patch");
    assert_eq!(chosen.review.revision, 1);
    assert_eq!(chosen.saved_version(), GroupVersion::Provisional(old));
    assert_eq!(chosen.choices, draft.choices);
    assert!(matches!(
        store.apply_ocr_decision(&chosen, action, &at),
        Err(OcrDraftError::Invalid)
    ));
    drop(store);
    let mut store = SqliteReferenceCache::open(&db).expect("restart");
    let reopened = store.open_ocr(id).unwrap().unwrap();
    assert_eq!(
        replay(&store).version_state(&reopened),
        OcrVersionState::Confirmed(next)
    );
    publish(&mut store, 1300, "4.11");
    let newer = GameVersion::new("4.11").unwrap();
    assert_eq!(
        replay(&store).version_state(&reopened),
        OcrVersionState::Obsolete(newer)
    );
    publish(&mut store, 1400, "4.10");
    let fresh = replay(&store);
    let OcrVersionState::Choose(again) = fresh.version_state(&reopened) else {
        panic!("a label returning after another patch needs fresh consent");
    };
    assert_ne!(again, candidate);
    assert!(matches!(
        store.apply_ocr_decision(&reopened, action, &at),
        Err(OcrDraftError::Conflict)
    ));
    let updated = store
        .apply_ocr_decision(&reopened, OcrDecision::ConfirmVersion(&again.into()), &at)
        .unwrap();
    let earlier = store
        .apply_ocr_decision(&updated, OcrDecision::ObserveEarlier(time(950)), &at)
        .unwrap();
    assert_eq!(earlier.review.version, None);
    assert!(matches!(
        fresh.version_state(&earlier),
        OcrVersionState::Choose(_)
    ));
}
