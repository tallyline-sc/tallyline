// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Consistency of original shop cards with the chosen report side.

use super::{one_card, page, panels, reader};
use crate::shop::BoxLines;
use tallyline_recognition::api::model::{
    Expansion, NameDecision, Scan, Section, SectionAssignment, SectionReview,
};
use tallyline_recognition::api::{StitchingService, stitch_sections};
use tallyline_shared_kernel::api::model::{CommodityId, TradeSide};

#[test]
fn r_val_3_q_sections__a_wrong_side_is_distinct_from_an_unknown_section() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let known = read(&[("IN DEMAND x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let names = [NameDecision::Unique(CommodityId(2))];
    let first = page(1, 0, 30);
    let middle = page(2, 30, 70);
    let last = page(3, 70, 100);
    for lines in [
        &[("IN STOCK x", 40.)][..],
        &[("IN DEMAND x", 40.), ("SHOP QUANTITY", 70.)],
    ] {
        let disputed = read(lines).unwrap();
        let stitched = StitchingService::new(TradeSide::Sell)
            .stitch(&[
                Scan::new(first, &known, &names).unwrap(),
                Scan::new(middle, &disputed, &names).unwrap(),
                Scan::new(last, &none, &names).unwrap(),
            ])
            .unwrap();
        let coverage = stitched.coverage();
        assert_eq!(
            coverage.review(first.capture(), 0),
            Some(SectionReview::Consistent)
        );
        assert_eq!(
            coverage.review(middle.capture(), 0),
            Some(SectionReview::SideConflict)
        );
        assert_eq!(
            coverage.review(last.capture(), 0),
            Some(SectionReview::SectionUnknown)
        );
        assert_eq!(
            coverage.assignment(middle.capture(), 0),
            Some(SectionAssignment::Unknown)
        );
        assert_eq!(coverage.review(last.capture(), 1), None);
        assert!(
            stitched.rows()[0]
                .sources()
                .iter()
                .map(|s| s.capture())
                .eq([first.capture(), last.capture()])
        );
    }
}

#[test]
fn r_val_3_q_sections__unsupported_sections_remain_identifiable_across_pages() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let next = read(&[]).unwrap();
    let first = page(1, 0, 50);
    let last = page(2, 50, 100);
    for (label, section) in [
        ("SELLABLE CARGO x", Section::SellableCargo),
        ("NO DEMAND x", Section::NoDemand),
    ] {
        let start = read(&[(label, 40.)]).unwrap();
        let coverage =
            stitch_sections(TradeSide::Sell, vec![(last, &next), (first, &start)]).unwrap();
        for capture in [first.capture(), last.capture()] {
            assert_eq!(
                coverage.review(capture, 0),
                Some(SectionReview::UnsupportedSection(section))
            );
        }
    }
    let closed = read(&[("IN DEMAND +", 40.)]).unwrap();
    let coverage = stitch_sections(TradeSide::Sell, vec![(first, &closed)]).unwrap();
    assert_eq!(
        coverage.review(first.capture(), 0),
        Some(SectionReview::ClosedOrDisputed(Section::InDemand))
    );
}

#[test]
fn r_val_3_q_sections__a_contradictory_page_retains_unsupported_local_sections() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let next = read(&[]).unwrap();
    let first = page(1, 0, 50);
    let last = page(2, 50, 100);
    let start = read(&[("SELLABLE CARGO x", 40.), ("SHOP QUANTITY", 70.)]).unwrap();
    let coverage = stitch_sections(TradeSide::Buy, vec![(last, &next), (first, &start)]).unwrap();
    assert!(coverage.side_conflict(first.capture()));
    assert_eq!(
        coverage.assignment(first.capture(), 0),
        Some(SectionAssignment::Unknown)
    );
    assert_eq!(
        coverage.review(first.capture(), 0),
        Some(SectionReview::UnsupportedSection(Section::SellableCargo))
    );
    assert!(!coverage.side_conflict(last.capture()));
    assert_eq!(
        coverage.review(last.capture(), 0),
        Some(SectionReview::SectionUnknown)
    );
    assert!(!coverage.full_coverage());
}

#[test]
fn r_val_3_q_sections__contested_headings_block_a_source_but_missing_headings_do_not() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let disputed = read(&[("IN STOCK x", 40.), ("OUT OF STOCK x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let names = [NameDecision::Unique(CommodityId(3))];
    let first = page(1, 0, 50);
    let last = page(2, 50, 100);
    let result = StitchingService::new(TradeSide::Buy)
        .stitch(&[
            Scan::new(first, &disputed, &names).unwrap(),
            Scan::new(last, &none, &names).unwrap(),
        ])
        .unwrap();
    assert_eq!(
        result.coverage().review(first.capture(), 0),
        Some(SectionReview::ContestedHeading)
    );
    assert_eq!(
        result.coverage().review(last.capture(), 0),
        Some(SectionReview::SectionUnknown)
    );
    assert!(
        result.rows()[0]
            .sources()
            .iter()
            .map(|s| s.capture())
            .eq([last.capture()])
    );
}

#[test]
fn r_val_3_q_sections__a_split_toggle_conflict_does_not_make_a_known_section_unsupported() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let mut detector = BoxLines(&[("IN STOCK +", 5., 95., 42.), ("X", 145., 155., 43.)]);
    let shop = layout.read_shop(&panels, &mut detector).unwrap();
    assert_eq!(shop.headers()[0].expansion, Expansion::Conflict);
    let source = page(1, 0, 100);
    let coverage = stitch_sections(TradeSide::Buy, vec![(source, &shop)]).unwrap();
    assert_eq!(
        coverage.review(source.capture(), 0),
        Some(SectionReview::ClosedOrDisputed(Section::InStock))
    );
    assert_eq!(
        coverage.assignment(source.capture(), 0),
        Some(SectionAssignment::Excluded(Section::InStock))
    );
}

#[test]
fn r_val_3_q_sections__closed_sections_and_side_conflicts_are_independent() {
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let shop = reader(&layout, &panels)(&[("IN DEMAND +", 40.)]).unwrap();
    let source = page(1, 0, 100);
    let coverage = stitch_sections(TradeSide::Buy, vec![(source, &shop)]).unwrap();
    assert!(coverage.side_conflict(source.capture()));
    assert_eq!(
        coverage.review(source.capture(), 0),
        Some(SectionReview::ClosedOrDisputed(Section::InDemand))
    );
    assert_eq!(
        coverage.assignment(source.capture(), 0),
        Some(SectionAssignment::Unknown)
    );
}
