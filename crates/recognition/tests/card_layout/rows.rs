// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commodity sources within a single report group.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

use super::{card, page, panels, reader};
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    Confidence, FieldDecision, ListViewport, NameDecision, Scan, ScanError, ScrollError,
    SendThreshold, StitchError,
};
use tallyline_shared_kernel::api::model::{CommodityId, TradeSide};

const MEDICAL: CommodityId = CommodityId(42);
const ICE: CommodityId = CommodityId(23);

#[test]
fn r_ocr_11_q_rows__a_repeated_commodity_keeps_every_source_in_scroll_and_screen_order() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [card(112., 148.), card(62., 98.)];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let read = reader(&layout, &panels);
    let first = read(&[("IN DEMAND x", 40.)]).unwrap();
    let second = read(&[]).unwrap();
    let top = page(2, 0, 50);
    let end = page(1, 50, 100);
    let names = [NameDecision::Unique(ICE), NameDecision::Unique(MEDICAL)];
    let reversed = [NameDecision::Unique(MEDICAL), NameDecision::Unique(ICE)];
    let scans = [
        Scan::new(end, &second, &reversed).unwrap(),
        Scan::new(top, &first, &names).unwrap(),
    ];
    let grouped = api::StitchingService::new(TradeSide::Sell)
        .stitch(&scans)
        .unwrap();
    let rows = grouped.rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name(), &NameDecision::Unique(MEDICAL));
    assert_eq!(rows[1].name(), &NameDecision::Unique(ICE));
    for (row, index) in rows.iter().zip([1, 0]) {
        let sources = row.sources();
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].capture(), top.capture());
        assert_eq!(sources[0].card_index(), index);
        assert_eq!(sources[1].capture(), end.capture());
        assert_eq!(sources[1].card_index(), 1 - index);
    }
}

#[test]
fn r_ocr_11_q_rows__ambiguous_or_unreadable_cards_stay_separate_across_pages() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(
        &panels,
        viewport,
        &[card(56., 89.), card(96., 126.), card(132., 165.)],
    )
    .unwrap();
    let shop = reader(&layout, &panels)(&[("IN STOCK x", 40.)]).unwrap();
    let names = [
        NameDecision::Ambiguous(vec![MEDICAL, ICE]),
        NameDecision::Unmatched,
        NameDecision::LimitExceeded,
    ];
    let scans = [
        Scan::new(page(2, 50, 100), &shop, &names).unwrap(),
        Scan::new(page(1, 0, 50), &shop, &names).unwrap(),
    ];
    let group = api::StitchingService::new(TradeSide::Buy)
        .stitch(&scans)
        .unwrap();
    assert_eq!(group.rows().len(), 6);
    for (row, name) in group.rows().iter().zip(names.iter().cycle()) {
        assert_eq!(row.name(), name);
        assert_eq!(row.sources().len(), 1);
    }
    assert_ne!(group.rows()[0].sources(), group.rows()[3].sources());
}

#[test]
fn r_ocr_11_q_rows__known_exclusions_leave_only_the_supported_source() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let cargo = read(&[("SELLABLE CARGO x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let demand = read(&[("IN DEMAND x", 40.)]).unwrap();
    let excluded = read(&[("NO DEMAND x", 40.)]).unwrap();
    let names = [NameDecision::Unique(MEDICAL)];
    let eligible = page(3, 40, 60);
    let scans = [
        Scan::new(page(1, 0, 20), &cargo, &names).unwrap(),
        Scan::new(page(2, 20, 40), &none, &names).unwrap(),
        Scan::new(eligible, &demand, &names).unwrap(),
        Scan::new(page(4, 60, 80), &excluded, &names).unwrap(),
    ];
    let group = api::StitchingService::new(TradeSide::Sell)
        .stitch(&scans)
        .unwrap();
    assert_eq!(group.rows().len(), 1);
    let source = layout
        .field_source(0, eligible.capture(), eligible.instant())
        .unwrap();
    assert_eq!(group.rows()[0].sources(), &[source]);
    assert!(!group.coverage().full_coverage());
}

#[test]
fn r_ocr_11_q_rows__misaligned_or_invalid_names_never_enter_a_scan() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let shop = reader(&layout, &panels)(&[("IN DEMAND x", 40.)]).unwrap();
    let only = page(1, 0, 100);
    let known = NameDecision::Unique(ICE);
    assert_eq!(
        Scan::new(only, &shop, &[]).unwrap_err(),
        ScanError::CardCount
    );
    assert_eq!(
        Scan::new(only, &shop, &[known.clone(), NameDecision::Unmatched]).unwrap_err(),
        ScanError::CardCount
    );
    for invalid in [
        NameDecision::Unique(CommodityId(0)),
        NameDecision::Ambiguous(vec![CommodityId(0), ICE]),
    ] {
        assert_eq!(
            Scan::new(only, &shop, &[invalid]).unwrap_err(),
            ScanError::InvalidCommodity
        );
    }
    let names = [known];
    let repeated = [
        Scan::new(only, &shop, &names).unwrap(),
        Scan::new(only, &shop, &names).unwrap(),
    ];
    let service = api::StitchingService::new(TradeSide::Sell);
    assert_eq!(service.stitch(&[]).unwrap_err(), ScrollError::Empty);
    assert_eq!(
        service.stitch(&repeated).unwrap_err(),
        ScrollError::DuplicateCapture
    );
}

#[test]
fn r_ocr_11_q_rows__unknown_sections_remain_reviewable_without_establishing_coverage() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let known = read(&[("IN DEMAND x", 40.)]).unwrap();
    let unknown = read(&[]).unwrap();
    let first = page(1, 0, 40);
    let second = page(2, 50, 100);
    let names = [NameDecision::Unique(MEDICAL)];
    let scans = [
        Scan::new(first, &known, &names).unwrap(),
        Scan::new(second, &unknown, &names).unwrap(),
    ];
    let group = api::StitchingService::new(TradeSide::Sell)
        .stitch(&scans)
        .unwrap();
    assert_eq!(group.rows().len(), 1);
    let sources = group.rows()[0].sources();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[1].capture(), second.capture());
    assert_eq!(
        group.coverage().assignment(second.capture(), 0),
        Some(api::model::SectionAssignment::Unknown)
    );
    assert!(!group.coverage().full_coverage());
}

#[test]
fn r_ocr_11_q_rows__a_side_conflict_cannot_turn_a_known_exclusion_into_an_unknown_row() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let known = read(&[("IN STOCK x", 40.)]).unwrap();
    let names = [NameDecision::Unique(MEDICAL)];
    for lines in [
        &[("SELLABLE CARGO x", 40.)][..],
        &[("SELLABLE CARGO x", 40.), ("SHOP QUANTITY", 70.)],
    ] {
        let conflicting = read(lines).unwrap();
        let other = page(2, 50, 100);
        let scans = [
            Scan::new(page(1, 0, 50), &known, &names).unwrap(),
            Scan::new(other, &conflicting, &names).unwrap(),
        ];
        let group = api::StitchingService::new(TradeSide::Buy)
            .stitch(&scans)
            .unwrap();
        assert_eq!(group.rows().len(), 1);
        assert_eq!(group.rows()[0].sources().len(), 1);
        assert!(!group.coverage().full_coverage());
    }
}

#[test]
fn r_ocr_11_q_rows__only_a_name_inside_the_margin_can_raise_a_partial_only_warning() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [card(15., 53.), card(162., 205.)];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let partial = reader(&layout, &panels)(&[("IN DEMAND x", 65.)]).unwrap();
    let names = [NameDecision::Unique(ICE), NameDecision::Unique(MEDICAL)];
    let top = page(1, 0, 50);
    let clipped = Scan::new(top, &partial, &names).unwrap();
    let service = api::StitchingService::new(TradeSide::Sell);
    let group = service.stitch(std::slice::from_ref(&clipped)).unwrap();
    assert!(group.rows().is_empty());
    assert_eq!(group.partial_only().collect::<Vec<_>>(), vec![MEDICAL]);
    let other = super::one_card(&panels).unwrap();
    let complete = reader(&other, &panels)(&[]).unwrap();
    let next = Scan::new(page(2, 50, 100), &complete, &names[1..]).unwrap();
    let both = service.stitch(&[next, clipped]).unwrap();
    assert_eq!(both.rows().len(), 1);
    assert_eq!(both.rows()[0].sources().len(), 1);
    assert_eq!(both.partial_only().next(), None);
}

#[test]
fn r_ocr_11_q_rows__a_complete_excluded_card_also_clears_a_partial_only_warning() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[card(162., 205.)]).unwrap();
    let partial = reader(&layout, &panels)(&[]).unwrap();
    let other = super::one_card(&panels).unwrap();
    let excluded = reader(&other, &panels)(&[("NO DEMAND x", 40.)]).unwrap();
    let names = [NameDecision::Unique(MEDICAL)];
    let scans = [
        Scan::new(page(2, 50, 100), &partial, &names).unwrap(),
        Scan::new(page(1, 0, 50), &excluded, &names).unwrap(),
    ];
    let group = api::StitchingService::new(TradeSide::Sell)
        .stitch(&scans)
        .unwrap();
    assert!(group.rows().is_empty());
    assert_eq!(group.partial_only().next(), None);
}

#[test]
fn r_ocr_11_q_rows__candidate_evidence_includes_exclusions_and_names_on_partial_cards() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [
        card(15., 51.),
        card(65., 95.),
        card(110., 140.),
        card(162., 205.),
    ];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let shop = reader(&layout, &panels)(&[("NO DEMAND x", 54.), ("IN DEMAND x", 99.)]).unwrap();
    let outside = CommodityId(70);
    let alternative = CommodityId(71);
    let unknown = CommodityId(72);
    let names = [
        NameDecision::Unique(outside),
        NameDecision::Unique(ICE),
        NameDecision::Ambiguous(vec![MEDICAL, alternative]),
        NameDecision::Ambiguous(vec![alternative, unknown]),
    ];
    let scan = Scan::new(page(1, 0, 100), &shop, &names).unwrap();
    let group = api::StitchingService::new(TradeSide::Sell)
        .stitch(&[scan])
        .unwrap();
    assert_eq!(group.rows().len(), 1);
    assert_eq!(group.rows()[0].name(), &names[2]);
    assert!(group.partial_only().next().is_none());
    for id in [ICE, MEDICAL, alternative, unknown] {
        assert!(group.may_contain(id));
    }
    assert!(!group.may_contain(outside));
}

#[test]
fn r_ocr_11_q_rows__a_field_uses_only_its_row_sources_and_keeps_clock_uncertainty() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let known = read(&[("IN DEMAND x", 40.)]).unwrap();
    let none = read(&[]).unwrap();
    let names = [NameDecision::Unique(MEDICAL)];
    let first = page(1, 0, 50);
    let scans = [
        Scan::new(first, &known, &names).unwrap(),
        Scan::new(page(2, 50, 100), &none, &names).unwrap(),
    ];
    let group = api::StitchingService::new(TradeSide::Sell)
        .stitch(&scans)
        .unwrap();
    let score = Confidence::new(0.95).unwrap();
    let field = group.rows()[0]
        .compare_field(SendThreshold::default(), |source| {
            let price = if source.capture() == first.capture() {
                5200
            } else {
                5300
            };
            Some((price, score))
        })
        .unwrap();
    assert_eq!(field.decision(), FieldDecision::Ambiguous);
    assert_eq!(field.proposal(), None);
    assert_eq!(field.observations().len(), 2);
    assert!(
        field
            .observations()
            .iter()
            .all(|reading| reading.commodity() == MEDICAL)
    );
}

#[test]
fn r_ocr_11_q_rows__repeated_sources_in_one_capture_require_review_before_comparison() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout =
        api::assess_layout(&panels, viewport, &[card(65., 95.), card(110., 140.)]).unwrap();
    let shop = reader(&layout, &panels)(&[("IN STOCK x", 40.)]).unwrap();
    let names = [NameDecision::Unique(ICE), NameDecision::Unique(ICE)];
    let scan = Scan::new(page(1, 0, 100), &shop, &names).unwrap();
    let group = api::StitchingService::new(TradeSide::Buy)
        .stitch(&[scan])
        .unwrap();
    assert_eq!(group.rows().len(), 1);
    let row = &group.rows()[0];
    assert_eq!(row.sources().len(), 2);
    let score = Confidence::new(0.95).unwrap();
    let result = row.compare_field(SendThreshold::default(), |source| {
        (source.card_index() == 0).then_some((4200, score))
    });
    assert_eq!(result.unwrap_err(), StitchError::DuplicateCapture);
}

#[test]
fn r_ocr_11_q_rows__a_name_without_bounded_candidates_cannot_rule_out_a_good() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let shop = reader(&layout, &panels)(&[("IN DEMAND x", 40.)]).unwrap();
    for unknown in [
        NameDecision::Unmatched,
        NameDecision::LimitExceeded,
        NameDecision::Ambiguous(vec![]),
    ] {
        let names = [unknown];
        let scan = Scan::new(page(1, 0, 100), &shop, &names).unwrap();
        let group = api::StitchingService::new(TradeSide::Sell)
            .stitch(&[scan])
            .unwrap();
        assert!(group.may_contain(ICE));
        assert_eq!(
            group.rows()[0]
                .compare_field::<u32>(SendThreshold::default(), |_| None)
                .unwrap_err(),
            StitchError::UnresolvedCommodity
        );
    }
}

#[test]
fn r_ocr_11_q_rows__contested_headings_cannot_admit_excluded_cargo_for_field_comparison() {
    let panels = panels().unwrap();
    let layout = super::one_card(&panels).unwrap();
    let read = reader(&layout, &panels);
    let known = read(&[("IN DEMAND x", 40.)]).unwrap();
    let names = [NameDecision::Unique(ICE)];
    let eligible = page(2, 50, 100);
    for alternative in ["SELLABLE CARGO x", "NO DEMAND x", "IN DEMAND x"] {
        let disputed = read(&[("SELLABLE CARGO x", 40.), (alternative, 40.)]).unwrap();
        let scans = [
            Scan::new(page(1, 0, 50), &disputed, &names).unwrap(),
            Scan::new(eligible, &known, &names).unwrap(),
        ];
        let group = api::StitchingService::new(TradeSide::Sell)
            .stitch(&scans)
            .unwrap();
        assert_eq!(group.rows().len(), 1);
        assert_eq!(group.rows()[0].sources().len(), 1, "{alternative}");
        assert_eq!(group.rows()[0].sources()[0].capture(), eligible.capture());
        assert!(group.may_contain(ICE));
    }
}

#[test]
fn r_ocr_11_q_rows__a_scan_checks_the_whole_candidate_budget_before_accepting_names() {
    const LIMIT: usize = 16_384;
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout =
        api::assess_layout(&panels, viewport, &[card(65., 95.), card(110., 140.)]).unwrap();
    let shop = reader(&layout, &panels)(&[]).unwrap();
    let only = page(1, 0, 100);
    let at_limit = [
        NameDecision::Ambiguous(vec![ICE; LIMIT - 1]),
        NameDecision::Unique(MEDICAL),
    ];
    assert!(Scan::new(only, &shop, &at_limit).is_ok());
    let excess = [
        NameDecision::Ambiguous(vec![ICE; LIMIT]),
        NameDecision::Unique(MEDICAL),
    ];
    assert_eq!(
        Scan::new(only, &shop, &excess).unwrap_err(),
        ScanError::CandidateLimit
    );
}
