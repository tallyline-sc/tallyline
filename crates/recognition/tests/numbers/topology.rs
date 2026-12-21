// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent digit witnesses and vetoes before tolerance checks.

use super::{KIOSK, LIVE, ORE, observation, priced};
use crate::tone;
use tallyline_recognition::api::PriceCandidateEvaluator;
use tallyline_recognition::api::model::{
    Confidence, DigitEvidence, DigitShape, GlyphJudgement, PriceBasis, PriceDecision, PriceMatch,
    SendThreshold, TextSize,
};
use tallyline_shared_kernel::api::model::{Percent, TradeSide};

#[test]
fn r_ocr_6_q_price_r_val_2b_q_price__each_supported_confusion_needs_its_own_witness() {
    let snapshot = priced("2850").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let shapes = [
        ('0', DigitShape::Zero),
        ('6', DigitShape::Six),
        ('8', DigitShape::Eight),
        ('9', DigitShape::Nine),
    ];
    for (read, _) in shapes {
        for (target, shape) in shapes {
            let token = format!("2,85{read}/SCU");
            let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
            digits[3] = DigitEvidence::new(if read == target { 0.4 } else { 1.0 })
                .unwrap()
                .with_topology(GlyphJudgement::Witness(shape));
            let proposal = evaluator
                .evaluate(ORE, observation(&token, &digits).unwrap())
                .proposal()
                .unwrap();
            assert_eq!(proposal.value(), format!("285{target}").parse().unwrap());
            assert_eq!(proposal.confidence(), Confidence::new(0.85).unwrap());
            assert_eq!(proposal.basis(), PriceBasis::Witnessed);
            assert!(proposal.eligible_at(SendThreshold::default()));
            assert!(!proposal.eligible_at(SendThreshold::new(0.86).unwrap()));
        }
    }
}

#[test]
fn r_val_2b_q_price__veto_and_partial_witness_cannot_be_overruled_by_an_exact_prior() {
    let snapshot = priced("2616").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
        .with_price_tolerance(Percent::whole(0));
    let strong = DigitEvidence::new(1.0).unwrap();
    let mut digits = [strong; 4];
    digits[1] = strong.with_topology(GlyphJudgement::Veto);
    assert_eq!(
        evaluator.evaluate(ORE, observation("2,616/SCU", &digits).unwrap()),
        PriceDecision::Unreadable
    );
    digits[1] = strong.with_topology(GlyphJudgement::Witness(DigitShape::Six));
    digits[3] = DigitEvidence::new(0.1).unwrap();
    let partial = evaluator
        .evaluate(ORE, observation("2,010/SCU", &digits).unwrap())
        .proposal()
        .unwrap();
    assert_eq!(partial.basis(), PriceBasis::PriorOnly);
    assert!(!partial.eligible_at(SendThreshold::default()));
    digits[3] = strong.with_topology(GlyphJudgement::Witness(DigitShape::Eight));
    let original = evaluator
        .evaluate(ORE, observation("2,616/SCU", &digits).unwrap())
        .proposal()
        .unwrap();
    assert_eq!(original.value(), "2616".parse().unwrap());
    assert_eq!(original.comparison(), PriceMatch::WithinTolerance);
    assert_eq!(original.search(), PriceMatch::OutOfTolerance);
    assert_eq!(original.confidence(), Confidence::new(0.75).unwrap());
    assert!(!original.eligible_at(SendThreshold::default()));
}

#[test]
fn r_val_2b_q_price__letters_and_small_glyphs_cannot_gain_topology_support() {
    let snapshot = priced("2610").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
        .with_price_tolerance(Percent::whole(1));
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[1] = digits[1].with_topology(GlyphJudgement::Witness(DigitShape::Six));
    let from_letter = evaluator
        .evaluate(ORE, observation("2,G10/SCU", &digits).unwrap())
        .proposal()
        .unwrap();
    assert_eq!(from_letter.basis(), PriceBasis::Substitution);
    assert!(!from_letter.eligible_at(SendThreshold::default()));
    let mut small = observation("2,010/SCU", &digits).unwrap();
    small.size = TextSize::SmallText;
    let proposal = evaluator.evaluate(ORE, small).proposal().unwrap();
    assert_eq!(proposal.value(), "2010".parse().unwrap());
    assert!(!proposal.eligible_at(SendThreshold::default()));
}

#[test]
fn r_ocr_6_q_price__letters_and_weak_prefix_digits_allow_only_unwitnessed_variants() {
    for (token, prior) in [("2,B10/SCU", "2610"), ("8,585/SCU", "6585")] {
        let snapshot = priced(prior).unwrap();
        let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
            .with_price_tolerance(Percent::whole(1));
        let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
        digits[0] = DigitEvidence::new(0.3).unwrap();
        let proposal = evaluator
            .evaluate(ORE, observation(token, &digits).unwrap())
            .proposal()
            .unwrap();
        assert_eq!(proposal.value(), prior.parse().unwrap());
        assert_eq!(proposal.basis(), PriceBasis::PriorOnly);
        assert!(!proposal.eligible_at(SendThreshold::default()));
    }
}

#[test]
fn r_val_2b_q_price__tighter_settings_cannot_waive_mandatory_review()
-> Result<(), proptest::test_runner::TestError<(f32, f64, u32)>> {
    let snapshot = priced("2610").unwrap();
    let default = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[1] = DigitEvidence::new(0.61).unwrap();
    let base = default.evaluate(ORE, observation("2,010/SCU", &digits).unwrap());
    assert!(matches!(base, PriceDecision::Ambiguous(_)));
    crate::support::property_runner().run(
        &(0.80_f32..=1.0, 0.80_f64..=1.0, 0_u32..=40),
        |(digit, send, tolerance)| {
            let threshold = SendThreshold::new(send).unwrap();
            let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
                .with_digit_threshold(super::DigitThreshold::new(digit).unwrap())
                .with_price_tolerance(Percent::whole(tolerance));
            for token in ["2,010/SCU", "2,610/SCU", "Unreadable"] {
                let decision = evaluator.evaluate(ORE, observation(token, &digits).unwrap());
                proptest::prop_assert!(
                    !decision
                        .proposal()
                        .is_some_and(|p| p.eligible_at(threshold))
                );
            }
            Ok(())
        },
    )
}

#[test]
fn r_val_2b_q_price__contradicted_fallback_preserves_letter_provenance() {
    let snapshot = crate::catalogue::cached(LIVE, [super::goods(), super::kiosk()]);
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[3] = digits[3].with_topology(GlyphJudgement::Witness(DigitShape::Eight));
    let proposal = evaluator
        .evaluate(ORE, observation("2,G10/SCU", &digits).unwrap())
        .proposal()
        .unwrap();
    assert_eq!(proposal.value(), "2610".parse().unwrap());
    assert_eq!(proposal.basis(), PriceBasis::Substitution);
    assert!(!proposal.eligible_at(SendThreshold::default()));
}

#[test]
fn the_measured_price_region_caps_both_literal_and_witnessed_prices() {
    let snapshot = priced("2850").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let (_, profile, _) = tone::reference_profile().unwrap();
    let strong = DigitEvidence::new(1.0).unwrap();
    let mut repaired = [strong; 4];
    repaired[3] = DigitEvidence::new(0.4)
        .unwrap()
        .with_topology(GlyphJudgement::Witness(DigitShape::Zero));
    for (token, digits, basis) in [
        ("2,850/SCU", [strong; 4], PriceBasis::AsRead),
        ("2,856/SCU", repaired, PriceBasis::Witnessed),
    ] {
        let clean = evaluator
            .evaluate(ORE, observation(token, &digits).unwrap())
            .proposal()
            .unwrap();
        assert_eq!(clean.basis(), basis);
        assert!(clean.eligible_at(SendThreshold::default()));
        for (strokes, body, white) in [
            (80, 0xff41_4141, 0xffb5_b5b5),
            (80, 0xff41_4141, 0xffb4_b4b4),
            (50, 0xff80_2020, 0xffff_ffff),
            (50, 0xff55_5555, 0xffff_ffff),
        ] {
            let mut mask = [false; 400];
            mask[..strokes].fill(true);
            let mut price = observation(token, &digits).unwrap();
            price.tone = profile.assess(tone::tone_sample(&mask, body, white).unwrap());
            let proposal = evaluator.evaluate(ORE, price).proposal().unwrap();
            assert_eq!(proposal.value(), clean.value());
            assert_eq!(proposal.basis(), clean.basis());
            assert_eq!(proposal.comparison(), clean.comparison());
            assert_eq!(proposal.confidence(), Confidence::new(0.75).unwrap());
            assert!(!proposal.eligible_at(SendThreshold::default()));
        }
    }
}

#[test]
fn an_unmeasured_price_region_cannot_authorise_a_clean_reading() {
    let snapshot = priced("2850").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let (_, profile, _) = tone::reference_profile().unwrap();
    let digits = [DigitEvidence::new(1.0).unwrap(); 4];
    let mut price = observation("2,850/SCU", &digits).unwrap();
    let evidence = tone::tone_sample(&[false; 400], 0xff80_2020, 0xffff_ffff).unwrap();
    price.tone = profile.assess(evidence);
    assert_eq!(evaluator.evaluate(ORE, price), PriceDecision::Unreadable);
}
