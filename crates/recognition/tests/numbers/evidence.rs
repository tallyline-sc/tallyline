// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading limits and required review outside the reference band.

use super::{KIOSK, LIVE, ORE, goods, kiosk, observation, priced};
use crate::catalogue::cached;
use tallyline_recognition::api::PriceCandidateEvaluator;
use tallyline_recognition::api::model::{
    Confidence, DigitEvidence, PriceBasis, PriceDecision, PriceGeometry, PriceMatch, SendThreshold,
    TextSize,
};
use tallyline_shared_kernel::api::model::TradeSide;

#[test]
fn r_ocr_6_q_price__an_outlier_preserves_the_observation_and_needs_deviation_review() {
    let snapshot = priced("500").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    for (probability, expected) in [(0.8, 0.95), (0.79, 0.75)] {
        let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
        digits[1] = DigitEvidence::new(probability).unwrap();
        let proposal = evaluator
            .evaluate(ORE, observation("2,010/SCU", &digits).unwrap())
            .proposal()
            .unwrap();
        assert_eq!(proposal.value(), "2010".parse().unwrap());
        assert_eq!(proposal.comparison(), PriceMatch::OutOfTolerance);
        assert_eq!(proposal.confidence(), Confidence::new(expected).unwrap());
        assert!(!proposal.eligible_at(SendThreshold::default()));
    }
}

#[test]
fn r_ocr_6_q_price__small_or_unmeasured_text_cannot_supply_a_clean_price() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 3];
    for (size, expected) in [(TextSize::SmallText, 0.75), (TextSize::Unmeasured, 0.30)] {
        let mut reading = observation("500/SCU", &digits).unwrap();
        reading.size = size;
        let decision = evaluator.evaluate(ORE, reading);
        assert_eq!(decision.confidence(), Confidence::new(expected).unwrap());
        if size == TextSize::SmallText {
            let proposal = decision.proposal().unwrap();
            assert_eq!(proposal.comparison(), PriceMatch::NoReference);
            assert!(!proposal.eligible_at(SendThreshold::default()));
        } else {
            assert_eq!(decision, PriceDecision::Unreadable);
        }
    }
}

#[test]
fn r_val_2b_q_price__only_a_witnessed_currency_strip_can_be_clean() {
    let snapshot = priced("8585").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let aligned = PriceGeometry {
        currency: 0..10,
        first_character: 1..10,
    };
    let missed = PriceGeometry {
        currency: 0..10,
        first_character: 10..14,
    };
    let overlap = PriceGeometry {
        currency: 0..10,
        first_character: 7..14,
    };
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 5];
    digits[0] = DigitEvidence::new(0.7).unwrap();
    for (token, evidence, geometry) in [
        ("98,585/SCU", digits.as_slice(), Some(&aligned)),
        ("¤8,585/5CU", &digits[1..], None),
        ("8,585/SCU", &digits[1..], Some(&missed)),
    ] {
        let mut reading = observation(token, evidence).unwrap();
        reading.geometry = geometry;
        let proposal = evaluator.evaluate(ORE, reading).proposal().unwrap();
        assert_eq!(proposal.value(), "8585".parse().unwrap());
        assert_eq!(proposal.basis(), PriceBasis::AsRead);
        assert_eq!(proposal.confidence(), Confidence::new(0.95).unwrap());
    }
    for geometry in [None, Some(&overlap)] {
        let mut reading = observation("98,585/SCU", &digits).unwrap();
        reading.geometry = geometry;
        let proposal = evaluator.evaluate(ORE, reading).proposal().unwrap();
        assert_eq!(proposal.value(), "8585".parse().unwrap());
        assert_eq!(proposal.basis(), PriceBasis::PriorOnly);
        assert_eq!(proposal.confidence(), Confidence::new(0.75).unwrap());
        assert!(!proposal.eligible_at(SendThreshold::default()));
    }
}

#[test]
fn r_val_2b_q_price__unresolved_prefixes_stay_visible_even_without_a_prior() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 5];
    let decision = evaluator.evaluate(ORE, observation("98,585/SCU", &digits).unwrap());
    assert_eq!(
        decision,
        PriceDecision::Ambiguous(["8585", "98585"].map(|v| v.parse().unwrap()).to_vec())
    );
    let equal = evaluator.evaluate(ORE, observation("08,585/SCU", &digits).unwrap());
    assert_eq!(equal.confidence(), Confidence::new(0.75).unwrap());
}

#[test]
fn r_val_2b_q_price__substitutions_remain_uncertain_after_exact_scaling() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 4];
    for (token, len, expected) in [
        ("B,585/SCU", 4, "8585"),
        ("2.GK/SCU", 2, "2600"),
        ("2.O9M/SCU", 3, "2090000"),
    ] {
        let proposal = evaluator
            .evaluate(ORE, observation(token, &digits[..len]).unwrap())
            .proposal()
            .unwrap();
        assert_eq!(proposal.value(), expected.parse().unwrap());
        assert_eq!(proposal.basis(), PriceBasis::Substitution);
        assert_eq!(proposal.confidence(), Confidence::new(0.75).unwrap());
        assert!(!proposal.eligible_at(SendThreshold::default()));
    }
}

#[test]
fn r_ocr_6_q_price__bounds_apply_across_prefixes_without_partial_results() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let weak = DigitEvidence::new(0.2).unwrap();
    let cap = evaluator.evaluate(ORE, observation("288888/SCU", &[weak; 6]).unwrap());
    assert_eq!(cap.proposal().unwrap().value(), "288888".parse().unwrap());
    for (token, len) in [
        ("2888888/SCU", 7),
        ("988888/SCU", 6),
        ("288888888888888888888888888/SCU", 27),
    ] {
        let digits = vec![weak; len];
        let decision = evaluator.evaluate(ORE, observation(token, &digits).unwrap());
        assert_eq!(decision, PriceDecision::LimitExceeded);
        assert!(decision.proposal().is_none());
    }
}

#[test]
fn r_ocr_6_q_price__misaligned_or_unsupported_inputs_do_not_score() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 5];
    assert!(DigitEvidence::new(f32::NAN).is_none());
    assert!(DigitEvidence::new(1.01).is_none());
    for (token, len) in [
        ("2,010/SCU", 3),
        ("2,010/SCU", 5),
        ("2,010/UNIT", 4),
        ("2,010X/SCU", 4),
        ("2,01X/SCU", 3),
        ("B,585/SCU", 3),
    ] {
        assert_eq!(
            evaluator.evaluate(ORE, observation(token, &digits[..len]).unwrap()),
            PriceDecision::Unreadable
        );
    }
    for (terminal, commodity, environment) in [
        (KIOSK, super::CommodityId(77), LIVE),
        (super::TerminalId(88), ORE, LIVE),
        (KIOSK, ORE, super::UexEnvironment::Ptu),
    ] {
        let other = PriceCandidateEvaluator::new(&snapshot, environment, terminal, TradeSide::Sell);
        assert_eq!(
            other.evaluate(commodity, observation("2,010/SCU", &digits[..4]).unwrap()),
            PriceDecision::Unreadable
        );
    }
}

#[test]
fn r_ocr_6_q_price__tiny_text_retains_the_original_as_a_correction_hint() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 4];
    let mut reading = observation("2,010/SCU", &digits).unwrap();
    reading.size = TextSize::TextTooSmall;
    let hint = evaluator.evaluate(ORE, reading).proposal().unwrap();
    assert_eq!(hint.value(), "2010".parse().unwrap());
    assert_eq!(hint.confidence(), Confidence::new(0.30).unwrap());
    assert!(!hint.eligible_at(SendThreshold::default()));
}

#[test]
fn r_ocr_6_q_price__tiny_text_never_ranks_variants_above_correction() {
    let snapshot = priced("2850").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[3] = DigitEvidence::new(0.7).unwrap();
    let mut reading = observation("2,850/SCU", &digits).unwrap();
    reading.size = TextSize::TextTooSmall;
    let hint = evaluator.evaluate(ORE, reading);
    assert_eq!(hint.confidence(), Confidence::new(0.30).unwrap());
    assert_eq!(hint.proposal().unwrap().value(), "2850".parse().unwrap());
}

#[test]
fn r_ocr_6_q_price__inexact_comparison_is_distinct_from_an_invalid_token() {
    let snapshot = priced("0.0000000000000000000000000001").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 12];
    let decision = evaluator.evaluate(ORE, observation("200000000000/SCU", &digits).unwrap());
    assert_eq!(decision, PriceDecision::PrecisionUnavailable);
    assert!(decision.proposal().is_none());
    assert_eq!(decision.confidence(), Confidence::new(0.30).unwrap());
}

#[test]
fn r_ocr_6_q_price__whole_layout_keeps_a_decimal_conflict_distinct_from_unreadable() {
    let snapshot = cached(LIVE, [goods(), kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let digits = [DigitEvidence::new(1.0).unwrap(); 3];
    for token in ["2,01/SCU", "¤1,50/SCU", "1.50/SCU"] {
        let decision = evaluator.evaluate(ORE, observation(token, &digits).unwrap());
        assert_eq!(decision, PriceDecision::Inconsistent(TextSize::Normal));
        let mut tiny = observation(token, &digits).unwrap();
        tiny.size = TextSize::TextTooSmall;
        let tiny_decision = evaluator.evaluate(ORE, tiny);
        assert_eq!(
            tiny_decision,
            PriceDecision::Inconsistent(TextSize::TextTooSmall)
        );
        assert_eq!(tiny_decision.confidence(), Confidence::new(0.30).unwrap());
        assert!(decision.proposal().is_none());
        assert_eq!(decision.confidence(), Confidence::new(0.75).unwrap());
    }
}
