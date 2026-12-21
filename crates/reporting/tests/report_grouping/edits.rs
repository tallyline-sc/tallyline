// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit changes to the scan membership of a Draft.

use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{
    GroupDestination, GroupingError, ReportId, ReportMembership, ReportState, ScanForGrouping,
};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp, TradeSide};

#[test]
fn r_ocr_13__manual_split_is_exact_and_keeps_each_draft_separate_until_selected()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![
            super::scan(1, 0)?,
            super::scan(2, 1)?,
            super::scan(3, 2)?,
        ])
        .expect("group");
    let [group] = groups.as_slice() else {
        panic!("one group")
    };
    let draft = super::existing(41, group)?;
    let split = draft
        .split(&[super::capture(3), super::capture(1)])
        .expect("choose two sources");
    assert_eq!(
        split.retained().observed_at(),
        CaptureInstant::Certain(Timestamp::from_millis(1))
    );
    assert_eq!(
        split.selected().observed_at(),
        CaptureInstant::Certain(Timestamp::from_millis(0))
    );
    let retained = super::existing(41, split.retained())?;
    let selected = super::existing(42, split.selected())?;
    assert_eq!(
        grouper.merge_candidates(retained, &[retained, selected]),
        Ok(vec![ReportId(42)])
    );
    assert_eq!(
        [super::ids(split.retained()), super::ids(split.selected())],
        [
            vec![super::capture(2)],
            vec![super::capture(1), super::capture(3)]
        ]
    );
    for selection in [
        vec![],
        vec![super::capture(2), super::capture(2)],
        vec![super::capture(9)],
        vec![super::capture(3), super::capture(2), super::capture(1)],
    ] {
        assert_eq!(
            draft.split(&selection).unwrap_err(),
            GroupingError::InvalidSelection
        );
    }
    let released = ReportMembership::new(draft.id(), ReportState::Released, draft.group())?;
    assert_eq!(
        released.split(&[super::capture(1)]).unwrap_err(),
        GroupingError::NotDraft
    );
    assert_eq!(
        grouper.merge_candidates(released, &[]),
        Err(GroupingError::NotDraft)
    );
    Ok(())
}

#[test]
fn r_ocr_13__an_explicit_merge_keeps_uncertain_time_and_refuses_incompatible_sources()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![
            super::scan(1, 0)?,
            ScanForGrouping::new(
                super::capture(2),
                Some(TerminalId(7)),
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Uncertain(Timestamp::from_seconds(1)),
            )?,
            ScanForGrouping::new(
                super::capture(3),
                None,
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(10_000)),
            )?,
            ScanForGrouping::new(
                super::capture(4),
                Some(TerminalId(7)),
                Some(TradeSide::Sell),
                GameEnvironment::Live,
                CaptureInstant::Certain(Timestamp::from_millis(20_000)),
            )?,
            super::scan(5, 1_000_000)?,
        ])
        .expect("distinct groups");
    let [first, uncertain, unresolved, sell, separate] = groups.as_slice() else {
        panic!("five groups")
    };
    let left = super::existing(1, first)?;
    let joined = super::existing(2, uncertain)?
        .merge(left)
        .expect("explicit merge");
    assert_eq!(
        joined.observed_at(),
        CaptureInstant::Uncertain(Timestamp::from_seconds(0))
    );
    assert_eq!(
        joined
            .scans()
            .map(|scan| scan.instant())
            .collect::<Vec<_>>(),
        [
            CaptureInstant::Certain(Timestamp::from_seconds(0)),
            CaptureInstant::Uncertain(Timestamp::from_seconds(1)),
        ]
    );
    assert_eq!(grouper.destination(&joined, &[]), Ok(GroupDestination::New));
    let right = super::existing(5, separate)?;
    assert_eq!(
        super::members(&[right.merge(left).expect("explicit time override")]),
        [vec![super::capture(1), super::capture(5)]]
    );
    assert_eq!(
        left.merge(super::existing(3, unresolved)?).unwrap_err(),
        GroupingError::IncompatibleKey
    );
    assert_eq!(
        left.merge(super::existing(4, sell)?).unwrap_err(),
        GroupingError::IncompatibleKey
    );
    assert_eq!(
        left.merge(super::existing(2, first)?).unwrap_err(),
        GroupingError::DuplicateCapture
    );
    assert_eq!(
        left.merge(left).unwrap_err(),
        GroupingError::InvalidReportId
    );
    let released = ReportMembership::new(right.id(), ReportState::Queued, right.group())?;
    assert_eq!(left.merge(released).unwrap_err(), GroupingError::NotDraft);
    assert_eq!(released.merge(left).unwrap_err(), GroupingError::NotDraft);
    Ok(())
}

#[test]
fn r_ocr_13__unconfirmed_times_cannot_decide_a_window_or_bypass_duplicate_detection()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![
            super::scan(1, 0)?,
            ScanForGrouping::new(
                super::capture(2),
                Some(TerminalId(7)),
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Uncertain(Timestamp::from_seconds(601)),
            )?,
            super::scan(3, 602_000)?,
        ])
        .expect("three groups");
    let [first, uncertain, last] = groups.as_slice() else {
        panic!("one isolated uncertain source")
    };
    let joined = super::existing(1, first)?
        .merge(super::existing(2, uncertain)?)
        .expect("explicit merge");
    assert_eq!(
        grouper.destination(&joined, &[super::existing(3, last)?]),
        Ok(GroupDestination::New)
    );
    assert_eq!(
        grouper.destination(&joined, &[super::existing(4, first)?]),
        Err(GroupingError::DuplicateCapture)
    );
    Ok(())
}
