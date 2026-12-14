// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reconciliation of supplied values from complete commodity cards.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "stitching/order.rs"]
mod order;
#[path = "support/panels.rs"]
mod panels;
mod support;

use panels::{card, panels};
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CaptureLayout, CardBorder, CardField, Confidence, FieldDecision, LayoutRefusal, ListViewport,
    SendThreshold, StitchError,
};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, PricePerScu, Timestamp};

const FIRST: CaptureId = CaptureId::from_sha256([1; 32]);
const START: CaptureInstant = CaptureInstant::Certain(Timestamp::from_seconds(1));

const SECOND: CaptureId = CaptureId::from_sha256([2; 32]);
const GOOD: CommodityId = CommodityId(42);

fn single_card() -> Result<CaptureLayout, LayoutRefusal> {
    let panels = panels().map_err(|_| LayoutRefusal::Card)?;
    let viewport = ListViewport::new(30., 190., 50)?;
    api::assess_layout(&panels, viewport, &[card(40., 100.)])
}

#[test]
fn r_ocr_11_q_fields__only_complete_cards_become_sources_in_their_original_positions() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let mut partial = card(112., 192.);
    partial.bottom = CardBorder::Estimated([192.; 2]);
    let layout = api::assess_layout(&panels, viewport, &[partial, card(40., 100.)]).unwrap();
    assert!(layout.field_source(0, FIRST, START).is_none());
    assert!(layout.field_source(2, FIRST, START).is_none());
    let source = layout.field_source(1, FIRST, START).unwrap();
    assert_eq!(source.capture(), FIRST);
    assert_eq!(source.card_index(), 1);
    assert_eq!(source.instant(), START);
}

#[test]
fn r_ocr_11_q_fields__at_one_minute_only_the_newer_price_is_proposed_and_needs_confirmation() {
    let layout = single_card().unwrap();
    let end = CaptureInstant::Certain(Timestamp::from_seconds(61));
    let before = layout.field_source(0, FIRST, START).unwrap();
    let after = layout.field_source(0, SECOND, end).unwrap();
    let clean = Confidence::new(0.95).unwrap();
    let old = CardField::new(before, GOOD, "4293".parse::<PricePerScu>().unwrap(), clean);
    let new = CardField::new(after, GOOD, "4297".parse::<PricePerScu>().unwrap(), clean);
    for input in [vec![old, new], vec![new, old]] {
        let field = api::stitch_field(input, SendThreshold::default()).unwrap();
        assert_eq!(field.decision(), FieldDecision::Superseded);
        assert_eq!(field.proposal(), Some(new.value()));
        assert_eq!(field.observations(), &[old, new]);
        assert_eq!(field.confidence(), Confidence::new(0.75).unwrap());
        assert_eq!(new.confidence(), clean);
        assert_eq!(new.source(), after);
        assert_eq!(new.value().to_string(), "4297");
    }
}

#[test]
fn r_ocr_11_q_fields__both_originals_must_meet_the_effective_raise_only_threshold() {
    let layout = single_card().unwrap();
    let end = CaptureInstant::Certain(Timestamp::from_seconds(u64::MAX));
    let before = layout.field_source(0, FIRST, START).unwrap();
    let after = layout.field_source(0, SECOND, end).unwrap();
    let strict = SendThreshold::new(0.90).unwrap();
    for invalid in [0.799_999, 1.01, f64::NAN, f64::INFINITY] {
        assert!(SendThreshold::new(invalid).is_none());
    }
    assert!(SendThreshold::new(1.0).is_some());
    for invalid in [-0.001, 1.001, f64::INFINITY, f64::NAN] {
        assert!(Confidence::new(invalid).is_none());
    }
    for (threshold, minimum) in [(SendThreshold::default(), 0.80), (strict, 0.90)] {
        let exact = Confidence::new(minimum).unwrap();
        let lower = Confidence::new(minimum.next_down()).unwrap();
        for (a, b, expected) in [
            (exact, exact, FieldDecision::Superseded),
            (lower, exact, FieldDecision::Ambiguous),
            (exact, lower, FieldDecision::Ambiguous),
        ] {
            let input = vec![
                CardField::new(before, GOOD, 8, a),
                CardField::new(after, GOOD, 6, b),
            ];
            assert_eq!(
                api::stitch_field(input, threshold).unwrap().decision(),
                expected
            );
        }
    }
}

#[test]
fn r_ocr_11_q_fields__repeated_values_do_not_supply_a_witness_or_erase_a_lower_cap() {
    let layout = single_card().unwrap();
    let before = layout.field_source(0, FIRST, START).unwrap();
    let end = CaptureInstant::Uncertain(Timestamp::from_seconds(1));
    let after = layout.field_source(0, SECOND, end).unwrap();
    let clean = Confidence::new(0.95).unwrap();
    let earlier = CardField::new(before, GOOD, "4293".parse::<PricePerScu>().unwrap(), clean);
    let threshold = SendThreshold::default();
    let single = api::stitch_field(vec![earlier], threshold).unwrap();
    assert_eq!(single.confidence(), clean);
    assert_eq!(single.decision(), FieldDecision::Consistent);
    for score in [0.30, 0.75, 0.95] {
        let cap = Confidence::new(score).unwrap();
        let same = CardField::new(after, GOOD, "4293.00".parse::<PricePerScu>().unwrap(), cap);
        for input in [vec![same, earlier], vec![earlier, same]] {
            let field = api::stitch_field(input, threshold).unwrap();
            assert_eq!(field.decision(), FieldDecision::Consistent);
            assert_eq!(field.proposal().unwrap(), earlier.value());
            assert_eq!(field.confidence(), cap);
            assert_eq!(field.observations().len(), 2);
        }
    }
}

#[test]
fn r_ocr_11_q_fields__empty_groups_mixed_goods_and_duplicate_captures_are_refused() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout =
        api::assess_layout(&panels, viewport, &[card(40., 100.), card(110., 170.)]).unwrap();
    let before = layout.field_source(0, FIRST, START).unwrap();
    let after = layout.field_source(0, SECOND, START).unwrap();
    let repeated = layout
        .field_source(
            1,
            FIRST,
            CaptureInstant::Certain(Timestamp::from_seconds(91)),
        )
        .unwrap();
    let confidence = Confidence::new(0.95).unwrap();
    let a = CardField::new(before, GOOD, 8, confidence);
    let b = CardField::new(after, GOOD, 6, confidence);
    let unknown = CardField::new(before, CommodityId(0), 8, confidence);
    let other = CardField::new(after, CommodityId(3), 8, confidence);
    let duplicate = CardField::new(repeated, GOOD, 4, confidence);
    for (input, message) in [
        (vec![], StitchError::Empty),
        (vec![unknown], StitchError::UnresolvedCommodity),
        (vec![a, other], StitchError::DifferentCommodity),
        (vec![b, a, b], StitchError::DuplicateCapture),
        (vec![a, b, duplicate], StitchError::DuplicateCapture),
    ] {
        assert_eq!(
            api::stitch_field(input, SendThreshold::default()),
            Err(message)
        );
    }
}

#[test]
fn r_ocr_11_q_fields__the_larger_relative_clearance_is_a_hint_only_and_ties_do_not_choose_a_source()
{
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let middle = api::assess_layout(&panels, viewport, &[card(70., 150.)]).unwrap();
    let mut tilted = card(80., 150.);
    tilted.bottom = CardBorder::Detected([150., 178.]);
    let edge = api::assess_layout(&panels, viewport, &[tilted]).unwrap();
    let score = Confidence::new(0.95).unwrap();
    let a = CardField::new(
        middle.field_source(0, SECOND, START).unwrap(),
        GOOD,
        2,
        score,
    );
    let b = CardField::new(edge.field_source(0, FIRST, START).unwrap(), GOOD, 5, score);
    let tied = CardField::new(
        middle.field_source(0, FIRST, START).unwrap(),
        GOOD,
        5,
        score,
    );
    for input in [vec![a, b], vec![b, a]] {
        let field = api::stitch_field(input, SendThreshold::default()).unwrap();
        assert_eq!(field.decision(), FieldDecision::Ambiguous);
        assert_eq!(field.proposal(), None);
        assert_eq!(field.suggestion(), Some(&a));
    }
    let field = api::stitch_field(vec![tied, a], SendThreshold::default()).unwrap();
    assert_eq!(field.suggestion(), None);
    assert_eq!(field.proposal(), None);
}

#[test]
fn r_ocr_11_q_fields__ambiguity_never_raises_lower_assessments_or_uses_an_uncertain_clock_as_a_tiebreak()
 {
    let layout = single_card().unwrap();
    let near = CaptureInstant::Certain(Timestamp::from_seconds(2));
    let late = CaptureInstant::Certain(Timestamp::from_seconds(122));
    let unknown = CaptureInstant::Uncertain(Timestamp::from_seconds(u64::MAX));
    let clean = Confidence::new(0.95).unwrap();
    let low = Confidence::new(0.30).unwrap();
    let middle = CardField::new(
        layout.field_source(0, SECOND, near).unwrap(),
        GOOD,
        8,
        clean,
    );
    let far = layout
        .field_source(0, CaptureId::from_sha256([3; 32]), late)
        .unwrap();
    let last = CardField::new(far, GOOD, 4, clean);
    for (instant, score, cap) in [
        (START, low, low),
        (unknown, clean, Confidence::new(0.60).unwrap()),
    ] {
        let first = CardField::new(
            layout.field_source(0, FIRST, instant).unwrap(),
            GOOD,
            8,
            score,
        );
        let field = api::stitch_field(vec![last, first, middle], SendThreshold::default()).unwrap();
        assert_eq!(field.decision(), FieldDecision::Ambiguous);
        assert_eq!(field.proposal(), None);
        assert_eq!(field.confidence(), cap);
    }
}

#[test]
fn r_ocr_11_q_fields__mirrored_fractional_clearances_are_tied() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let top = api::assess_layout(&panels, viewport, &[card(40.1, 100.1)]).unwrap();
    let bottom = api::assess_layout(&panels, viewport, &[card(119.9, 179.9)]).unwrap();
    let score = Confidence::new(0.95).unwrap();
    let a = CardField::new(top.field_source(0, FIRST, START).unwrap(), GOOD, 9, score);
    let b = CardField::new(
        bottom.field_source(0, SECOND, START).unwrap(),
        GOOD,
        8,
        score,
    );
    for input in [vec![a, b], vec![b, a]] {
        let field = api::stitch_field(input, SendThreshold::default()).unwrap();
        assert_eq!(field.suggestion(), None);
    }
}
