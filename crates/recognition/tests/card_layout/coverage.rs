// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Section assignment across supplied shop pages.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "cargo.rs"]
mod cargo;
#[path = "cargo_boxes.rs"]
mod cargo_boxes;
#[path = "combined.rs"]
mod combined;
#[path = "rows.rs"]
mod rows;
#[path = "section_review.rs"]
mod section_review;

use super::shop::Detector;
use super::{card, panels};
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CaptureLayout, LayoutRefusal, ListViewport, PreparedPanels, ScrollPage, ScrollThumb, Section,
    SectionAssignment, ShopReading,
};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, TradeSide};

const FIRST: CaptureId = CaptureId::from_sha256([3; 32]);
const SECOND: CaptureId = CaptureId::from_sha256([1; 32]);
const THIRD: CaptureId = CaptureId::from_sha256([2; 32]);
const CLOCK: CaptureInstant = CaptureInstant::Uncertain(Timestamp::from_seconds(1));

fn one_card(panels: &PreparedPanels) -> Result<CaptureLayout, LayoutRefusal> {
    let viewport = ListViewport::new(30., 190., 50)?;
    api::assess_layout(panels, viewport, &[card(65., 95.)])
}

fn reader<'a>(
    layout: &'a CaptureLayout,
    panels: &'a PreparedPanels,
) -> impl Fn(&[(&str, f64)]) -> Result<ShopReading, LayoutRefusal> + 'a {
    |observations| layout.read_shop(panels, &mut Detector(observations))
}

fn page(id: u8, start: u32, end: u32) -> ScrollPage {
    ScrollPage::new(
        CaptureId::from_sha256([id; 32]),
        CLOCK,
        ScrollThumb::new(start, end, 100),
    )
}

#[test]
fn r_ocr_11_q_coverage__the_open_section_crosses_a_proven_join_until_the_next_local_heading() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [card(120., 160.), card(65., 95.)];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("IN STOCK x", 40.)]).unwrap();
    let second = read(&[("OUT OF STOCK x", 105.)]).unwrap();
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 50, 100));
    let end = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(50, 100, 100));
    let result = api::stitch_sections(TradeSide::Buy, vec![(end, &second), (top, &first)]).unwrap();
    assert_eq!(
        result.assignment(FIRST, 0),
        Some(SectionAssignment::Local(Section::InStock))
    );
    assert_eq!(
        result.assignment(SECOND, 1),
        Some(SectionAssignment::Inherited(Section::InStock))
    );
    assert_eq!(
        result.assignment(SECOND, 0),
        Some(SectionAssignment::Local(Section::OutOfStock))
    );
    assert_eq!(result.assignment(SECOND, 2), None);
    assert!(result.full_coverage());
}

#[test]
fn r_ocr_11_q_coverage__a_gap_absent_thumb_or_tied_position_never_transfers_the_previous_header() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("IN STOCK x", 40.)]).unwrap();
    let second = read(&[("OUT OF STOCK x", 105.)]).unwrap();
    let top = ScrollPage::new(
        FIRST,
        CaptureInstant::Certain(Timestamp::from_seconds(1)),
        ScrollThumb::new(0, 50, 100),
    );
    for position in [
        ScrollThumb::new(51, 100, 100),
        None,
        ScrollThumb::new(0, 100, 100),
    ] {
        let end = ScrollPage::new(SECOND, CLOCK, position);
        let result =
            api::stitch_sections(TradeSide::Buy, vec![(top, &first), (end, &second)]).unwrap();
        assert_eq!(
            result.assignment(SECOND, 0),
            Some(SectionAssignment::Unknown)
        );
        assert!(!result.full_coverage());
    }
}

#[test]
fn r_ocr_11_q_coverage__contested_headings_neither_inherit_nor_supply_an_open_section() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 1, 3));
    let middle = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(1, 2, 3));
    let end = ScrollPage::new(THIRD, CLOCK, ScrollThumb::new(2, 3, 3));
    let open = read(&[("IN STOCK x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    for y in [40., 110.] {
        let disputed = read(&[("IN STOCK x", y), ("OUT OF STOCK x", y)]).unwrap();
        let coverage = api::stitch_sections(
            TradeSide::Buy,
            vec![(top, &open), (middle, &disputed), (end, &none)],
        )
        .unwrap();
        if y < 65. {
            assert_eq!(
                coverage.assignment(SECOND, 0),
                Some(SectionAssignment::Unknown)
            );
        } else {
            assert_eq!(
                coverage.assignment(SECOND, 0),
                Some(SectionAssignment::Inherited(Section::InStock))
            );
        }
        assert_eq!(
            coverage.assignment(THIRD, 0),
            Some(SectionAssignment::Unknown)
        );
        assert!(!coverage.full_coverage());
    }
}

#[test]
fn r_ocr_11_q_coverage__collapsed_unknown_or_incompatible_headers_never_complete_a_side() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 1, 2));
    let end = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(1, 2, 2));
    let first = read(&[("IN STOCK x", 40.)]).unwrap();
    for label in ["IN STOCK +", "IN STOCK", "NO DEMAND x", "IN DEMAND x"] {
        let second = read(&[(label, 45.), ("OUT OF STOCK x", 108.)]).unwrap();
        let coverage =
            api::stitch_sections(TradeSide::Buy, vec![(top, &first), (end, &second)]).unwrap();
        assert!(!coverage.full_coverage(), "{label}");
        assert_eq!(
            coverage.assignment(SECOND, 0).unwrap().row_section(),
            (label == "IN STOCK").then_some(Section::InStock)
        );
    }
}

#[test]
fn r_ocr_11_q_coverage__a_heading_in_the_overlap_blocks_inheritance() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("IN STOCK x", 40.), ("OUT OF STOCK x", 140.)]).unwrap();
    let second = read(&[]).unwrap();
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 60, 100));
    for (offset, expected) in [
        (10, SectionAssignment::Unknown),
        (42, SectionAssignment::Unknown),
        (50, SectionAssignment::Inherited(Section::OutOfStock)),
    ] {
        let end = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(offset, 100, 100));
        let result =
            api::stitch_sections(TradeSide::Buy, vec![(top, &first), (end, &second)]).unwrap();
        assert_eq!(
            result.assignment(SECOND, 0),
            Some(expected),
            "offset {offset}"
        );
        assert_eq!(result.full_coverage(), offset == 50);
    }
}

#[test]
fn r_ocr_11_q_coverage__the_exclusion_survives_multiple_pages() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 1, 3));
    let middle = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(1, 2, 3));
    let end = ScrollPage::new(THIRD, CLOCK, ScrollThumb::new(2, 3, 3));
    let first = read(&[("SELLABLE CARGO x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let final_page = read(&[("IN DEMAND x", 40.), ("NO DEMAND x", 140.)]).unwrap();
    let coverage = api::stitch_sections(
        TradeSide::Sell,
        vec![(middle, &none), (end, &final_page), (top, &first)],
    )
    .unwrap();
    for capture in [FIRST, SECOND] {
        assert_eq!(
            coverage.assignment(capture, 0),
            Some(SectionAssignment::Excluded(Section::SellableCargo))
        );
        assert_eq!(coverage.assignment(capture, 0).unwrap().row_section(), None);
    }
    assert_eq!(
        coverage.assignment(THIRD, 0).unwrap().row_section(),
        Some(Section::InDemand)
    );
    assert!(coverage.full_coverage());
}

#[test]
fn r_ocr_11_q_coverage__side_conflicts_block_local_and_inherited_assignments() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 1, 3));
    let middle = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(1, 2, 3));
    let end = ScrollPage::new(THIRD, CLOCK, ScrollThumb::new(2, 3, 3));
    let first = read(&[("IN DEMAND x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    for observations in [
        &[("SHOP QUANTITY", 70.)][..],
        &[("IN STOCK x", 110.)],
        &[("SHOP QUANTITY", 70.), ("IN DEMAND x", 40.)],
    ] {
        let conflicting = read(observations).unwrap();
        let coverage = api::stitch_sections(
            TradeSide::Sell,
            vec![(top, &first), (middle, &conflicting), (end, &none)],
        )
        .unwrap();
        for capture in [SECOND, THIRD] {
            assert_eq!(
                coverage.assignment(capture, 0),
                Some(SectionAssignment::Unknown),
                "{observations:?}"
            );
        }
        assert!(!coverage.full_coverage());
    }
}

#[test]
fn r_ocr_11_q_coverage__neither_capture_identity_nor_time_breaks_competing_header_ties() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let cargo = read(&[("SELLABLE CARGO x", 40.)]).unwrap();
    let demand = read(&[("IN DEMAND x", 40.)]).unwrap();
    let next = read(&[("NO DEMAND x", 110.)]).unwrap();
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 50, 100));
    let end = ScrollPage::new(THIRD, CLOCK, ScrollThumb::new(50, 100, 100));
    for instant in [CLOCK, CaptureInstant::Certain(Timestamp::from_seconds(2))] {
        let tied = ScrollPage::new(SECOND, instant, ScrollThumb::new(0, 1, 2));
        for (one, two) in [(&cargo, &demand), (&demand, &cargo)] {
            let result =
                api::stitch_sections(TradeSide::Sell, vec![(tied, two), (end, &next), (top, one)])
                    .unwrap();
            assert_eq!(
                result.assignment(THIRD, 0),
                Some(SectionAssignment::Unknown)
            );
            assert!(!result.full_coverage());
        }
    }
}

#[test]
fn r_ocr_11_q_coverage__an_earlier_page_with_a_later_heading_prevents_a_conflicting_transfer() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("NO DEMAND x", 140.)]).unwrap();
    let second = read(&[("IN DEMAND x", 40.)]).unwrap();
    let third = read(&[]).unwrap();
    let top = ScrollPage::new(FIRST, CLOCK, ScrollThumb::new(0, 60, 100));
    for (middle_end, next_start) in [(70, 40), (50, 50)] {
        let middle = ScrollPage::new(SECOND, CLOCK, ScrollThumb::new(10, middle_end, 100));
        let end = ScrollPage::new(THIRD, CLOCK, ScrollThumb::new(next_start, 100, 100));
        let result = api::stitch_sections(
            TradeSide::Sell,
            vec![(top, &first), (middle, &second), (end, &third)],
        )
        .unwrap();
        assert_eq!(
            result.assignment(THIRD, 0),
            Some(SectionAssignment::Unknown)
        );
        assert!(!result.full_coverage());
    }
}

#[test]
fn r_ocr_11_q_coverage__nested_pages_cannot_hide_a_later_heading_on_the_outer_page() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let outer = read(&[("NO DEMAND x", 140.)]).unwrap();
    let inner = read(&[("IN DEMAND x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let end = page(4, 50, 100);
    let coverage = api::stitch_sections(
        TradeSide::Sell,
        vec![
            (page(1, 0, 90), &outer),
            (page(2, 10, 30), &inner),
            (page(3, 30, 50), &inner),
            (end, &none),
        ],
    )
    .unwrap();
    assert_eq!(
        coverage.assignment(end.capture(), 0),
        Some(SectionAssignment::Unknown)
    );
    assert!(!coverage.full_coverage());
}

#[test]
fn r_ocr_11_q_coverage__tied_starts_dispute_the_longer_extent_in_either_order() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let excluded = read(&[("NO DEMAND x", 40.)]).unwrap();
    let open = read(&[("IN DEMAND x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    for (a, b) in [(1, 2), (2, 1)] {
        let short = page(a, 0, 20);
        let long = page(b, 0, 70);
        let end = page(4, 80, 100);
        let group = api::stitch_sections(
            TradeSide::Sell,
            vec![
                (short, &open),
                (long, &excluded),
                (page(3, 40, 80), &open),
                (end, &none),
            ],
        )
        .unwrap();
        assert_eq!(
            group.assignment(end.capture(), 0),
            Some(SectionAssignment::Unknown)
        );
    }
}

#[test]
fn r_ocr_11_q_coverage__a_fresh_heading_beyond_the_dispute_restores_the_exclusion() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("IN DEMAND x", 140.)]).unwrap();
    let none = read(&[]).unwrap();
    for (y, expected) in [
        (134., SectionAssignment::Unknown),
        (150., SectionAssignment::Excluded(Section::NoDemand)),
    ] {
        let middle = read(&[("NO DEMAND x", y)]).unwrap();
        let end = page(3, 70, 100);
        let group = api::stitch_sections(
            TradeSide::Sell,
            vec![
                (page(1, 0, 50), &first),
                (page(2, 10, 70), &middle),
                (end, &none),
            ],
        )
        .unwrap();
        assert_eq!(
            group.assignment(end.capture(), 0),
            Some(expected),
            "heading at {y}"
        );
        assert!(!group.full_coverage());
    }
}
