// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chronology, capture session scope and preview decisions.

use super::versions::{LIVE, key, sample};
use std::time::Duration;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::GameVersion;
use tallyline_recognition::api::model::{
    Confidence, FrozenBaseline, LayoutTheme, LayoutVersions, VersionFinding, VersionReviewSession,
};
use tallyline_shared_kernel::api::model::{Timestamp, TradeSide, UexEnvironment};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__an_unmeasured_layout_keeps_the_cap_and_privacy_review() {
    let history = GameVersionHistory::default();
    let key = key(LayoutTheme::Blue).unwrap();
    let versions = LayoutVersions::unvalidated(key);
    let version = GameVersion::new("Patch A").unwrap();
    let finding = versions.classify(LIVE, version, &history);
    assert_eq!(finding, VersionFinding::UnvalidatedGameVersion);
    assert_eq!(
        finding.cap(Confidence::new(0.97).unwrap()),
        Confidence::new(0.75).unwrap()
    );
    assert_eq!(
        finding.cap(Confidence::new(0.30).unwrap()),
        Confidence::new(0.30).unwrap()
    );
    assert!(finding.requires_preview());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__order_comes_only_from_observations_and_a_rollback_restores_the_cap() {
    let profile = key(LayoutTheme::Orange).unwrap();
    let baseline = FrozenBaseline::new(profile, 9, 10).unwrap();
    let versions = LayoutVersions::evaluate(
        baseline,
        &[
            sample(1, profile, TradeSide::Buy).unwrap(),
            sample(2, profile, TradeSide::Sell).unwrap(),
        ],
    )
    .unwrap();
    let mut history = GameVersionHistory::default();
    let earlier = GameVersion::new("Z").unwrap();
    let unknown = GameVersion::new("0").unwrap();
    let check = |label, history: &GameVersionHistory| versions.classify(LIVE, label, history);
    history
        .observe(Timestamp::from_seconds(1), "Z", Some("Patch A"))
        .unwrap();
    assert_eq!(
        check(earlier, &history),
        VersionFinding::UnvalidatedGameVersion
    );
    history
        .observe(Timestamp::from_seconds(2), "Patch A", Some("Z"))
        .unwrap();
    let older = check(earlier, &history);
    assert_eq!(older, VersionFinding::ObservedEarlier);
    assert!(older.requires_preview());
    assert_eq!(
        older.cap(Confidence::new(0.95).unwrap()),
        Confidence::new(0.95).unwrap()
    );
    assert_eq!(
        check(unknown, &history),
        VersionFinding::UnvalidatedGameVersion
    );
    assert_eq!(
        versions.classify(UexEnvironment::Ptu, earlier, &history),
        VersionFinding::UnvalidatedGameVersion
    );
    history
        .observe(Timestamp::from_seconds(3), "Z", None)
        .unwrap();
    assert_eq!(
        check(earlier, &history),
        VersionFinding::UnvalidatedGameVersion
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__acknowledgement_is_session_local_and_keeps_the_preview_and_other_caps() {
    let finding = VersionFinding::UnvalidatedGameVersion;
    let start = || VersionReviewSession::start(Timestamp::from_seconds(1), Duration::from_secs(10));
    let ordinary = start();
    let clean = Confidence::new(0.95).unwrap();
    let low = Confidence::new(0.60).unwrap();
    let cap = Confidence::new(0.75).unwrap();
    assert_eq!(ordinary.apply(finding, clean), cap);
    let lifted = ordinary.acknowledge_version_warning();
    assert_eq!(lifted.apply(finding, clean), clean);
    assert_eq!(lifted.apply(finding, low), low);
    assert_eq!(lifted.apply(finding, cap), cap);
    assert!(finding.requires_preview());
    assert_eq!(start().apply(finding, clean), cap);
    let next = lifted.observe_capture(Timestamp::from_seconds(11));
    assert_eq!(next.apply(finding, clean), clean);
    let last = next.observe_capture(Timestamp::from_seconds(21));
    assert_eq!(last.apply(finding, clean), clean);
    let fresh = last.observe_capture(Timestamp::from_millis(31_001));
    assert_eq!(fresh.apply(finding, clean), cap);
    let reversed = fresh
        .acknowledge_version_warning()
        .observe_capture(Timestamp::from_seconds(30));
    assert_eq!(reversed.apply(finding, clean), cap);
}
