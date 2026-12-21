// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Geometric coverage in a single report group.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

mod support;

use proptest::prelude::{TestCaseError, prop_assert_eq};
use proptest::test_runner::TestError;
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    ScrollCoverage, ScrollError, ScrollGap, ScrollPage, ScrollThumb,
};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

const TOP: CaptureId = CaptureId::from_sha256([3; 32]);
const BOTTOM: CaptureId = CaptureId::from_sha256([1; 32]);

fn certain(seconds: u64) -> CaptureInstant {
    CaptureInstant::Certain(Timestamp::from_seconds(seconds))
}

#[test]
fn r_ocr_11_q_coverage__touching_pages_in_different_resolutions_need_no_shared_row() {
    let top = ScrollPage::new(
        TOP,
        certain(60),
        Some(ScrollThumb::new(0, 40, 100).unwrap()),
    );
    let bottom = ScrollPage::new(
        BOTTOM,
        certain(1),
        Some(ScrollThumb::new(80, 200, 200).unwrap()),
    );
    for input in [vec![top, bottom], vec![bottom, top]] {
        let group = api::order_captures(input).unwrap();
        assert_eq!(group.pages(), &[top, bottom]);
        assert_eq!(group.coverage(), &ScrollCoverage::Complete);
        assert_eq!(top.capture(), TOP);
        assert_eq!(top.instant(), certain(60));
        assert_eq!(top.thumb(), ScrollThumb::new(0, 40, 100));
    }
}

const MIDDLE: CaptureId = CaptureId::from_sha256([2; 32]);

#[test]
fn r_ocr_11_q_coverage__the_union_detects_both_missing_ends_and_a_one_unit_hole() {
    let top = ScrollPage::new(
        TOP,
        certain(60),
        Some(ScrollThumb::new(1, 200, 400).unwrap()),
    );
    let inner = ScrollPage::new(
        MIDDLE,
        certain(90),
        Some(ScrollThumb::new(4, 9, 20).unwrap()),
    );
    let bottom = ScrollPage::new(
        BOTTOM,
        certain(1),
        Some(ScrollThumb::new(501, 999, 1000).unwrap()),
    );
    let group = api::order_captures(vec![bottom, inner, top]).unwrap();
    assert_eq!(group.pages(), &[top, inner, bottom]);
    assert_eq!(
        group.coverage(),
        &ScrollCoverage::Gaps(vec![
            ScrollGap::Before(TOP),
            ScrollGap::Between(TOP, BOTTOM),
            ScrollGap::After(BOTTOM),
        ])
    );
    let full = ScrollPage::new(TOP, certain(10), Some(ScrollThumb::new(0, 1, 1).unwrap()));
    let group = api::order_captures(vec![inner, full, bottom]).unwrap();
    assert_eq!(group.coverage(), &ScrollCoverage::Complete);
}

#[test]
fn r_ocr_11_q_coverage__unknown_thumbs_preserve_measured_order_and_prevent_full_coverage() {
    let a = ScrollPage::new(TOP, certain(60), ScrollThumb::new(0, 1, 2));
    let b = ScrollPage::new(BOTTOM, certain(1), ScrollThumb::new(1, 2, 2));
    let missing = ScrollPage::new(MIDDLE, certain(10), None);
    for input in [
        vec![a, missing, b],
        vec![b, a, missing],
        vec![missing, b, a],
    ] {
        let group = api::order_captures(input).unwrap();
        assert_eq!(group.coverage(), &ScrollCoverage::Unknown);
        assert_eq!(group.pages(), &[a, b, missing]);
    }
    let unknown = CaptureInstant::Uncertain(Timestamp::from_seconds(0));
    let a = ScrollPage::new(TOP, certain(2), None);
    let b = ScrollPage::new(MIDDLE, certain(10), None);
    let c = ScrollPage::new(BOTTOM, unknown, None);
    let group = api::order_captures(vec![c, b, a]).unwrap();
    assert_eq!(group.pages(), &[a, b, c]);
    assert_eq!(group.coverage(), &ScrollCoverage::Unknown);
}

#[test]
fn r_ocr_11_q_coverage__empty_or_duplicate_groups_and_invalid_extents_cannot_establish_coverage() {
    for (a, b, track) in [(0, 0, 0), (1, 0, 2), (5, 5, 10), (0, 6, 5)] {
        assert!(ScrollThumb::new(a, b, track).is_none());
    }
    let top = ScrollPage::new(TOP, certain(60), ScrollThumb::new(0, 1, 2));
    let same = ScrollPage::new(TOP, certain(1), ScrollThumb::new(1, 2, 2));
    assert_eq!(api::order_captures(vec![]), Err(ScrollError::Empty));
    assert_eq!(
        api::order_captures(vec![same, top]),
        Err(ScrollError::DuplicateCapture)
    );
}

#[test]
fn r_ocr_11_q_coverage__the_covered_track_matches_the_union_of_visible_cells()
-> Result<(), TestError<Vec<(u8, u8)>>> {
    const CELLS: u8 = 32;
    let intervals = proptest::collection::vec((0_u8..CELLS, 0_u8..CELLS), 1..=16);
    support::property_runner().run(&intervals, |ranges| {
        let mut pages = Vec::new();
        let mut visible = vec![false; usize::from(CELLS)];
        for (index, (a, b)) in ranges.into_iter().enumerate() {
            let from = a.min(b);
            let until = a.max(b) + 1;
            visible[usize::from(from)..usize::from(until)].fill(true);
            let id = u8::try_from(index).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let scale = u32::from(id) + 1;
            let thumb = ScrollThumb::new(
                u32::from(from) * scale,
                u32::from(until) * scale,
                u32::from(CELLS) * scale,
            );
            pages.push(ScrollPage::new(
                CaptureId::from_sha256([id; 32]),
                certain(0),
                thumb,
            ));
        }
        let order = |input| {
            api::order_captures(input).map_err(|error| TestCaseError::fail(format!("{error:?}")))
        };
        let forward = order(pages.clone())?;
        pages.reverse();
        prop_assert_eq!(&forward, &order(pages)?);
        let gaps = visible
            .split(|cell| *cell)
            .filter(|gap| !gap.is_empty())
            .count();
        let actual = match forward.coverage() {
            ScrollCoverage::Complete => 0,
            ScrollCoverage::Gaps(list) => list.len(),
            ScrollCoverage::Unknown => return Err(TestCaseError::fail("all pages measured")),
        };
        prop_assert_eq!(actual, gaps);
        Ok(())
    })
}

#[test]
fn r_ocr_11_q_coverage__nearly_equal_endpoints_at_the_maximum_track_length_still_leave_a_gap() {
    let end = u32::MAX;
    let top = ScrollPage::new(TOP, certain(60), ScrollThumb::new(0, end - 2, end - 1));
    let bottom = ScrollPage::new(BOTTOM, certain(1), ScrollThumb::new(end - 1, end, end));
    for input in [vec![top, bottom], vec![bottom, top]] {
        let group = api::order_captures(input).unwrap();
        assert_eq!(
            group.coverage(),
            &ScrollCoverage::Gaps(vec![ScrollGap::Between(TOP, BOTTOM)])
        );
    }
}

#[test]
fn r_ocr_11_q_coverage__tied_starts_ignore_untrusted_times_and_preserve_the_longer_interval() {
    let unknown = |seconds| CaptureInstant::Uncertain(Timestamp::from_seconds(seconds));
    let long = ScrollPage::new(MIDDLE, unknown(0), ScrollThumb::new(0, 3, 5));
    let short = ScrollPage::new(BOTTOM, unknown(900), ScrollThumb::new(0, 1, 4));
    let end = ScrollPage::new(TOP, certain(1), ScrollThumb::new(60, 100, 100));
    for input in [vec![long, short, end], vec![end, short, long]] {
        let group = api::order_captures(input).unwrap();
        assert_eq!(group.pages(), &[short, long, end]);
        assert_eq!(group.coverage(), &ScrollCoverage::Complete);
    }
}
