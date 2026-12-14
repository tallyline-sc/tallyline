// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game version evidence for the scans of a report.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{
    CaptureInstant, EnvironmentMapping, GameEnvironment, GameVersion, VersionAtCapture,
};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{GroupingError, ScanForGrouping};
use tallyline_shared_kernel::api::model::{
    CaptureId, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_workflows::api;
use tallyline_workflows::api::model::{GroupVersion, ScanVersions};

fn evidence<'history>(
    dated: &ScanVersions<'history>,
) -> Vec<(CaptureId, VersionAtCapture<'history>)> {
    dated
        .sources()
        .iter()
        .map(|source| (source.capture(), source.version()))
        .collect()
}

fn scan(seed: u8, millis: u64) -> Result<ScanForGrouping, GroupingError> {
    ScanForGrouping::new(
        CaptureId::from_sha256([seed; 32]),
        Some(TerminalId(3)),
        Some(TradeSide::Sell),
        GameEnvironment::Hotfix,
        CaptureInstant::Certain(Timestamp::from_millis(millis)),
    )
}

#[test]
fn r_cap_3b_q_ocr__a_report_waits_for_a_fetch_and_the_last_provisional_capture_to_settle()
-> Result<(), GroupingError> {
    let patch = GameVersion::new("4.10").expect("published label");
    let first = scan(1, 100)?;
    let second = scan(2, 200)?;
    let groups = ReportGrouper::default()
        .group(vec![second, first])
        .expect("valid sources");
    let [group] = groups.as_slice() else {
        panic!("one report")
    };
    let mut history = GameVersionHistory::default();
    let mapping = EnvironmentMapping::default();
    assert!(api::scan_versions(group, &mapping, &history).is_none());
    history
        .observe(Timestamp::from_millis(100), "4.10", None)
        .expect("first fetch");
    let dated = api::scan_versions(group, &mapping, &history).expect("history");
    assert_eq!(dated.environment(), UexEnvironment::Live);
    assert_eq!(dated.assessment(), GroupVersion::Provisional(patch));
    assert_eq!(
        evidence(&dated),
        [
            (first.capture(), VersionAtCapture::Certain(patch)),
            (second.capture(), VersionAtCapture::Provisional(patch)),
        ]
    );
    history
        .observe(Timestamp::from_millis(250), "4.10", None)
        .expect("same patch");
    let confirmed = api::scan_versions(group, &mapping, &history).expect("history");
    assert_eq!(confirmed.assessment(), GroupVersion::Certain(patch));
    Ok(())
}

#[test]
fn r_cap_3b_q_ocr__a_patch_inside_the_window_preserves_both_versions_for_review()
-> Result<(), GroupingError> {
    let old = GameVersion::new("4.9").expect("published label");
    let patch = GameVersion::new("4.10").expect("published label");
    let first = scan(1, 100)?;
    let second = scan(2, 200)?;
    let groups = ReportGrouper::default()
        .group(vec![first, second])
        .expect("two scans");
    let [group] = groups.as_slice() else {
        panic!("one report")
    };
    let mut history = GameVersionHistory::default();
    let mapping = EnvironmentMapping::default();
    history
        .observe(Timestamp::from_millis(100), "4.9", None)
        .expect("old patch");
    history
        .observe(Timestamp::from_millis(200), "4.10", None)
        .expect("new patch");
    let dated = api::scan_versions(group, &mapping, &history).expect("history");
    assert_eq!(dated.assessment(), GroupVersion::Uncertain);
    assert_eq!(
        evidence(&dated),
        [
            (first.capture(), VersionAtCapture::Certain(old)),
            (second.capture(), VersionAtCapture::Certain(patch)),
        ]
    );
    let later = scan(3, 250)?;
    let batch = ReportGrouper::default()
        .group(vec![first, later])
        .expect("two scans");
    let [pending] = batch.as_slice() else {
        panic!("one report")
    };
    let mixed = api::scan_versions(pending, &mapping, &history).expect("history");
    assert_eq!(mixed.assessment(), GroupVersion::Uncertain);
    Ok(())
}

#[test]
fn r_cap_3b_q_ocr__missing_version_in_the_configured_environment_blocks_even_a_mixed_group()
-> Result<(), GroupingError> {
    let old = GameVersion::new("test-1").expect("published label");
    let patch = GameVersion::new("test-2").expect("published label");
    let patch_gap = scan(1, 150)?;
    let absent = scan(2, 300)?;
    let groups = ReportGrouper::default()
        .group(vec![patch_gap, absent])
        .expect("two scans");
    let [group] = groups.as_slice() else {
        panic!("one report")
    };
    let mut history = GameVersionHistory::default();
    let mapping = EnvironmentMapping::default()
        .with_environment(GameEnvironment::Hotfix, UexEnvironment::Ptu);
    history
        .observe(Timestamp::from_millis(100), "live", Some("test-1"))
        .expect("old patch");
    history
        .observe(Timestamp::from_millis(200), "live", Some("test-2"))
        .expect("new patch");
    history
        .observe(Timestamp::from_millis(300), "live", None)
        .expect("PTU offline");
    let dated = api::scan_versions(group, &mapping, &history).expect("history");
    assert_eq!(dated.environment(), UexEnvironment::Ptu);
    assert_eq!(dated.assessment(), GroupVersion::Unknown);
    assert_eq!(
        evidence(&dated),
        [
            (
                patch_gap.capture(),
                VersionAtCapture::Uncertain {
                    version: old,
                    alternative: Some(patch),
                }
            ),
            (absent.capture(), VersionAtCapture::Unknown),
        ]
    );
    history
        .observe(Timestamp::from_millis(400), "live", Some("test-3"))
        .expect("PTU available");
    let revised = api::scan_versions(group, &mapping, &history).expect("history");
    assert_eq!(revised.assessment(), GroupVersion::Uncertain);
    Ok(())
}
