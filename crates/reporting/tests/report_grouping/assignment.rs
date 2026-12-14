// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assignment of incoming scans to retained Drafts.

use std::time::Duration;

use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{
    GroupDestination, GroupingError, GroupingWindow, ReportGroup, ReportId, ReportMembership,
    ReportState, ScanForGrouping,
};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp, TradeSide};

#[test]
fn r_ocr_13__late_sources_offer_all_nearby_drafts_and_never_reopen_closed_reports()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![super::scan(1, 0)?, super::scan(2, 1_200_000)?])
        .expect("two distinct groups");
    let [first, second] = groups.as_slice() else {
        panic!("two groups")
    };
    let late = grouper
        .group(vec![super::scan(3, 600_000)?])
        .expect("late scan");
    let [incoming] = late.as_slice() else {
        panic!("one late group")
    };
    let left = super::existing(42, first)?;
    let right = super::existing(5, second)?;
    assert_eq!(
        grouper.destination(incoming, &[left, right]),
        Ok(GroupDestination::Choose(vec![ReportId(5), ReportId(42)]))
    );
    for state in [
        ReportState::Released,
        ReportState::Queued,
        ReportState::WaitingForCooldown(Timestamp::from_seconds(30)),
        ReportState::Submitted,
        ReportState::PartiallyAccepted,
        ReportState::OutcomeUnknown,
        ReportState::Rejected,
        ReportState::Withdrawn,
        ReportState::Discarded,
    ] {
        let closed = ReportMembership::new(left.id(), state, left.group())?;
        assert_eq!(
            grouper.destination(incoming, &[closed]),
            Ok(GroupDestination::New)
        );
        assert_eq!(
            grouper.destination(incoming, &[right, closed]),
            Ok(GroupDestination::Join(right.id()))
        );
    }
    Ok(())
}

#[test]
fn r_ocr_13__only_unique_certain_sources_can_join_an_existing_draft() -> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let one = |scans| {
        let groups = grouper.group(scans).expect("valid scans");
        let [group] = <[ReportGroup; 1]>::try_from(groups).expect("single group");
        group
    };
    let group = one(vec![super::scan(1, 0)?, super::scan(2, 600_000)?]);
    let draft = super::existing(1, &group)?;
    let other = one(vec![super::scan(3, 1_200_001)?]);
    let uncertain = one(vec![ScanForGrouping::new(
        super::capture(4),
        Some(TerminalId(7)),
        Some(TradeSide::Buy),
        GameEnvironment::Live,
        CaptureInstant::Uncertain(Timestamp::from_seconds(1)),
    )?]);
    let unknown = one(vec![ScanForGrouping::new(
        super::capture(5),
        Some(TerminalId(7)),
        None,
        GameEnvironment::Live,
        CaptureInstant::Certain(Timestamp::from_millis(5)),
    )?]);
    let sell = one(vec![ScanForGrouping::new(
        super::capture(6),
        Some(TerminalId(7)),
        Some(TradeSide::Sell),
        GameEnvironment::Live,
        CaptureInstant::Certain(Timestamp::from_millis(6)),
    )?]);
    for separate in [&other, &uncertain, &unknown, &sell] {
        assert_eq!(
            grouper.destination(separate, &[draft]),
            Ok(GroupDestination::New)
        );
        assert_eq!(
            grouper.destination(&group, &[super::existing(2, separate)?]),
            Ok(GroupDestination::New)
        );
    }
    let repeated = one(vec![super::scan(2, 1_800_000)?]);
    assert_eq!(
        grouper.destination(&repeated, &[draft]),
        Err(GroupingError::DuplicateCapture)
    );
    let discarded = ReportMembership::new(draft.id(), ReportState::Discarded, draft.group())?;
    assert_eq!(
        grouper.destination(&repeated, &[discarded]),
        Ok(GroupDestination::New)
    );
    Ok(())
}

#[test]
fn r_ocr_13__candidate_lists_reject_ambiguous_report_identities() -> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![super::scan(1, 0)?, super::scan(2, 1_000_000)?])
        .expect("two groups");
    let [first, second] = groups.as_slice() else {
        panic!("distinct groups")
    };
    let incoming = grouper
        .group(vec![super::scan(3, 500_000)?])
        .expect("one incoming group");
    let [middle] = incoming.as_slice() else {
        panic!("one candidate")
    };
    assert_eq!(
        grouper.destination(
            middle,
            &[super::existing(9, first)?, super::existing(9, second)?]
        ),
        Err(GroupingError::InvalidReportId)
    );
    assert_eq!(
        ReportMembership::new(ReportId(0), ReportState::Draft, first),
        Err(GroupingError::InvalidReportId)
    );
    assert_eq!(
        grouper.merge_candidates(super::existing(9, middle)?, &[super::existing(9, second)?]),
        Err(GroupingError::InvalidReportId)
    );
    Ok(())
}

#[test]
fn r_ocr_13__automatic_assignment_rechecks_the_current_window_but_preserves_manual_groups()
-> Result<(), GroupingError> {
    let groups = ReportGrouper::default()
        .group(vec![super::scan(1, 0)?, super::scan(2, 540_000)?])
        .expect("group within the original window");
    let [incoming] = groups.as_slice() else {
        panic!("one group")
    };
    let narrower =
        ReportGrouper::new(GroupingWindow::new(Duration::from_secs(60)).expect("one minute"));
    let drafts = narrower
        .group(vec![super::scan(3, 600_000)?])
        .expect("one draft");
    let [draft] = drafts.as_slice() else {
        panic!("one draft")
    };
    let existing_draft = super::existing(2, draft)?;
    assert_eq!(
        narrower.destination(incoming, &[existing_draft]),
        Err(GroupingError::OutsideWindow)
    );
    assert_eq!(
        narrower.destination(incoming, &[]),
        Err(GroupingError::OutsideWindow)
    );
    assert_eq!(
        narrower.merge_candidates(super::existing(1, incoming)?, &[existing_draft]),
        Ok(vec![existing_draft.id()])
    );
    assert_eq!(
        narrower.destination(draft, &[super::existing(1, incoming)?]),
        Ok(GroupDestination::Join(ReportId(1)))
    );
    Ok(())
}

#[test]
fn r_ocr_13__a_cooldown_sibling_cannot_hide_a_distinct_merge_offer() -> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper
        .group(vec![super::scan(1, 0)?, super::scan(2, 1)?])
        .expect("pair");
    let [group] = groups.as_slice() else {
        panic!("one group")
    };
    let split = super::existing(1, group)?
        .split(&[super::capture(2)])
        .expect("split");
    let source = super::existing(1, split.retained())?;
    let sibling = super::existing(2, split.retained())?;
    let other = super::existing(3, split.selected())?;
    for state in [
        ReportState::Draft,
        ReportState::Queued,
        ReportState::Submitted,
    ] {
        let shared = ReportMembership::new(sibling.id(), state, sibling.group())?;
        assert_eq!(
            grouper.merge_candidates(source, &[source, shared, other]),
            Ok(vec![other.id()])
        );
        assert_eq!(
            grouper.destination(source.group(), &[shared, other]),
            Err(GroupingError::DuplicateCapture)
        );
    }
    assert_eq!(
        source.merge(sibling).unwrap_err(),
        GroupingError::DuplicateCapture
    );
    Ok(())
}

#[test]
fn r_ocr_13__late_arrivals_match_actual_sources_inside_an_explicit_merge()
-> Result<(), GroupingError> {
    let grouper = ReportGrouper::default();
    let groups = grouper.group(vec![
        super::scan(1, 0)?,
        super::scan(2, 1_800_000)?,
        super::scan(3, 3_600_000)?,
    ])?;
    let [first, middle, last] = groups.as_slice() else {
        panic!("three separate groups")
    };
    let pair = super::existing(1, first)?.merge(super::existing(2, middle)?)?;
    let merged = super::existing(1, &pair)?.merge(super::existing(3, last)?)?;
    let draft = super::existing(1, &merged)?;
    for (time, expected) in [
        (900_000, GroupDestination::New),
        (1_800_001, GroupDestination::Join(draft.id())),
    ] {
        let late = grouper.group(vec![super::scan(4, time)?])?;
        let [one] = late.as_slice() else {
            panic!("one new observation")
        };
        assert_eq!(grouper.destination(one, &[draft])?, expected);
    }
    Ok(())
}
