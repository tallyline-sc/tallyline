// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scan membership through the Reporting application boundary.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "report_grouping/cargo.rs"]
mod cargo;
#[path = "report_grouping/missing.rs"]
mod missing;
#[path = "report_grouping/shop.rs"]
mod shop;
#[path = "support/catalogue.rs"]
mod support;

use std::time::Duration;

use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{
    GroupingError, GroupingWindow, ReportGroup, ReportId, ReportMembership, ReportState,
    ScanForGrouping,
};
use tallyline_shared_kernel::api::model::{CaptureId, TerminalId, Timestamp, TradeSide};

fn capture(seed: u8) -> CaptureId {
    CaptureId::from_sha256([seed; 32])
}

fn scan(seed: u8, millis: u64) -> Result<ScanForGrouping, GroupingError> {
    ScanForGrouping::new(
        capture(seed),
        Some(TerminalId(7)),
        Some(TradeSide::Buy),
        GameEnvironment::Live,
        CaptureInstant::Certain(Timestamp::from_millis(millis)),
    )
}

fn ids(group: &ReportGroup) -> Vec<CaptureId> {
    group.scans().map(ScanForGrouping::capture).collect()
}

fn members(groups: &[ReportGroup]) -> Vec<Vec<CaptureId>> {
    groups.iter().map(ids).collect()
}

#[test]
fn r_ocr_13__the_window_rolls_from_the_previous_capture_in_time_order() -> Result<(), GroupingError>
{
    let groups = ReportGrouper::default()
        .group(vec![
            scan(3, 1_200_000)?,
            scan(4, 1_800_001)?,
            scan(1, 0)?,
            scan(2, 600_000)?,
        ])
        .expect("valid captures");
    assert_eq!(
        members(&groups),
        [vec![capture(1), capture(2), capture(3)], vec![capture(4)]]
    );
    Ok(())
}

#[test]
fn r_ocr_13__interleaved_keys_preserve_separate_windows_for_each_launcher_channel()
-> Result<(), GroupingError> {
    let groups = ReportGrouper::default()
        .group(vec![
            scan(1, 0)?,
            ScanForGrouping::new(
                capture(2),
                Some(TerminalId(8)),
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(1)),
            )?,
            ScanForGrouping::new(
                capture(3),
                Some(TerminalId(7)),
                Some(TradeSide::Sell),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(2)),
            )?,
            ScanForGrouping::new(
                capture(4),
                Some(TerminalId(7)),
                Some(TradeSide::Buy),
                GameEnvironment::Hotfix,
                CaptureInstant::Certain(Timestamp::from_millis(3)),
            )?,
            scan(5, 600_000)?,
            ScanForGrouping::new(
                capture(6),
                Some(TerminalId(8)),
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(600_002)),
            )?,
        ])
        .expect("valid interleaved scans");
    assert_eq!(
        members(&groups),
        [
            vec![capture(1), capture(5)],
            vec![capture(2)],
            vec![capture(3)],
            vec![capture(4)],
            vec![capture(6)],
        ]
    );
    Ok(())
}

#[test]
fn r_ocr_13__uncertainty_cannot_bridge_two_reports_or_join_another_unknown()
-> Result<(), GroupingError> {
    let uncertain = |id| {
        ScanForGrouping::new(
            capture(id),
            Some(TerminalId(7)),
            Some(TradeSide::Buy),
            GameEnvironment::Live,
            CaptureInstant::Uncertain(Timestamp::from_seconds(500)),
        )
        .expect("valid terminal")
    };
    let groups = ReportGrouper::default()
        .group(vec![
            scan(1, 0)?,
            ScanForGrouping::new(
                capture(2),
                None,
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(1)),
            )?,
            ScanForGrouping::new(
                capture(3),
                None,
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(2)),
            )?,
            ScanForGrouping::new(
                capture(4),
                Some(TerminalId(7)),
                None,
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(3)),
            )?,
            ScanForGrouping::new(
                capture(5),
                Some(TerminalId(7)),
                None,
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(4)),
            )?,
            uncertain(7),
            uncertain(6),
            scan(8, 600_001)?,
        ])
        .expect("unresolved evidence remains available");
    let expected: Vec<_> = (1..=8).map(|id| vec![capture(id)]).collect();
    assert_eq!(members(&groups), expected);
    Ok(())
}

#[test]
fn r_ocr_13__duplicate_sources_and_zero_terminal_ids_refuse_the_whole_batch()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let unresolved = ScanForGrouping::new(
        capture(1),
        None,
        Some(TradeSide::Buy),
        GameEnvironment::Live,
        CaptureInstant::Certain(Timestamp::from_millis(0)),
    )?;
    assert_eq!(
        grouper
            .group(vec![unresolved, scan(1, 700_000)?])
            .unwrap_err(),
        GroupingError::DuplicateCapture
    );
    assert_eq!(
        ScanForGrouping::new(
            capture(2),
            Some(TerminalId(0)),
            None,
            GameEnvironment::Live,
            CaptureInstant::Certain(Timestamp::from_millis(1))
        ),
        Err(GroupingError::InvalidTerminal)
    );
    assert!(grouper.group(vec![]).expect("no scans").is_empty());
    Ok(())
}

#[test]
fn r_ocr_13__custom_windows_work_at_the_limit_of_the_unix_second_range() {
    let grouper = ReportGrouper::new(
        GroupingWindow::new(Duration::from_millis(1)).expect("one timestamp tick"),
    );
    let last = Timestamp::from_seconds(u64::MAX);
    let at = |id, millis| {
        ScanForGrouping::new(
            capture(id),
            Some(TerminalId(7)),
            Some(TradeSide::Buy),
            GameEnvironment::Live,
            CaptureInstant::Certain(
                last.checked_add(Duration::from_millis(millis))
                    .expect("same second"),
            ),
        )
        .expect("valid terminal")
    };
    let groups = grouper
        .group(vec![at(3, 999), at(2, 997), at(1, 996)])
        .expect("valid instants");
    assert_eq!(
        members(&groups),
        [vec![capture(1), capture(2)], vec![capture(3)]]
    );
    assert!(GroupingWindow::new(Duration::ZERO).is_err());
    assert!(GroupingWindow::new(Duration::from_micros(1_500)).is_err());
}

fn existing(id: u64, group: &ReportGroup) -> Result<ReportMembership<'_>, GroupingError> {
    ReportMembership::new(ReportId(id), ReportState::Draft, group)
}

#[path = "report_grouping/assignment.rs"]
mod assignment;
#[path = "report_grouping/edits.rs"]
mod edits;
