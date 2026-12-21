// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price proposals from aligned observations and a single reference snapshot.

use crate::catalogue::{NOW, cached};
use crate::tone;
use tallyline_recognition::api::PriceCandidateEvaluator;
use tallyline_recognition::api::model::{
    Confidence, DecimalPrices, DigitEvidence, DigitThreshold, PriceBasis, PriceDecision,
    PriceMatch, PriceObservation, SendThreshold, TextSize,
};
use tallyline_reference_data::api::model::{
    Commodity, CommodityAverages, EndpointData, PricePrior, PriceReferenceSource, PriorProvenance,
    PriorValues, ReferenceSnapshot, Terminal, TerminalPriors, TerminalText, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{
    CommodityId, Percent, PricePerScu, ScuQuantity, TerminalId, TradeSide,
};

#[path = "evidence.rs"]
mod evidence;
#[path = "topology.rs"]
mod topology;

const ORE: CommodityId = CommodityId(7);
const KIOSK: TerminalId = TerminalId(9);
const LIVE: UexEnvironment = UexEnvironment::Live;

fn terminal_price(value: PricePerScu) -> Result<EndpointData, Box<dyn std::error::Error>> {
    let row = PricePrior::new(
        ORE,
        TradeSide::Sell,
        PriorValues {
            price: value,
            stock: ScuQuantity::whole(0),
            status: None,
            container_sizes: Vec::new(),
        },
        PriorProvenance {
            game_version: "4.10".into(),
            modified_at: NOW,
        },
    )?;
    Ok(EndpointData::TerminalPriors(TerminalPriors::new(
        KIOSK,
        vec![row],
    )?))
}

fn priced(price: &str) -> Result<ReferenceSnapshot, Box<dyn std::error::Error>> {
    Ok(cached(
        LIVE,
        [goods(), kiosk(), terminal_price(price.parse()?)?],
    ))
}

fn goods() -> EndpointData {
    average(None)
}

fn average(sell: Option<PricePerScu>) -> EndpointData {
    EndpointData::Commodities(vec![Commodity::new(
        ORE,
        "Ore",
        "ORE",
        true,
        CommodityAverages::new(None, sell),
    )])
}

fn kiosk() -> EndpointData {
    EndpointData::Terminals(vec![Terminal::new(
        KIOSK,
        TerminalText {
            name: "Cargo office".into(),
            nickname: "Desk".into(),
            display_name: "Desk".into(),
            location: String::new(),
        },
        true,
    )])
}

fn observation<'a>(token: &'a str, digits: &'a [DigitEvidence]) -> Option<PriceObservation<'a>> {
    let (_, profile, reference) = tone::reference_profile()?;
    Some(PriceObservation {
        tone: profile.assess(reference),
        token,
        digits,
        decimals: DecimalPrices::WholeOnly,
        geometry: None,
        size: TextSize::Normal,
    })
}

#[test]
fn r_ocr_6_q_price__a_clean_price_keeps_its_last_digit_even_when_another_is_nearer() {
    for (token, value, prior) in [("2,850/SCU", "2850", "2850"), ("7,126/SCU", "7126", "7120")] {
        let snapshot = priced(prior).unwrap();
        let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
        let digits = [DigitEvidence::new(0.80).unwrap(); 4];
        let decision = evaluator.evaluate(ORE, observation(token, &digits).unwrap());
        let proposal = decision.proposal().unwrap();
        assert_eq!(proposal.value(), value.parse().unwrap());
        assert_eq!(proposal.confidence(), Confidence::new(0.95).unwrap());
    }
}

#[test]
fn r_ocr_6_q_price__uncertain_final_zero_keeps_all_plausible_variants_for_selection() {
    let snapshot = priced("2850").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell);
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[3] = DigitEvidence::new(0.79).unwrap();
    let decision = evaluator.evaluate(ORE, observation("2,850/SCU", &digits).unwrap());
    assert_eq!(
        decision,
        PriceDecision::Ambiguous(
            ["2850", "2856", "2858", "2859"]
                .map(|v| v.parse().unwrap())
                .to_vec()
        )
    );
    assert!(decision.proposal().is_none());
    assert_eq!(decision.confidence(), Confidence::new(0.60).unwrap());
}

#[test]
fn r_ocr_6_q_price__a_unique_repair_from_the_prior_always_requires_confirmation() {
    let snapshot = priced("2610").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
        .with_price_tolerance(Percent::whole(1));
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[1] = DigitEvidence::new(0.79).unwrap();
    let decision = evaluator.evaluate(ORE, observation("2,010/SCU", &digits).unwrap());
    let proposal = decision.proposal().unwrap();
    assert_eq!(proposal.value(), "2610".parse().unwrap());
    assert_eq!(proposal.confidence(), Confidence::new(0.75).unwrap());
    assert_eq!(proposal.basis(), PriceBasis::PriorOnly);
    assert!(!proposal.eligible_at(SendThreshold::default()));
}

#[test]
fn r_ocr_6_q_price__weak_digits_cannot_become_clean_when_the_prior_agrees() {
    let snapshot = priced("2610").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
        .with_price_tolerance(Percent::whole(1));
    for position in [0, 1, 2] {
        let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
        digits[position] = DigitEvidence::new(0.79).unwrap();
        let decision = evaluator.evaluate(ORE, observation("2,610/SCU", &digits).unwrap());
        let proposal = decision.proposal().unwrap();
        assert_eq!(proposal.value(), "2610".parse().unwrap());
        assert_eq!(proposal.basis(), PriceBasis::AsRead);
        assert_eq!(proposal.confidence(), Confidence::new(0.75).unwrap());
    }
}

#[test]
fn r_ocr_6_q_price__raising_the_digit_threshold_only_removes_certainty() {
    assert!(DigitThreshold::new(0.79).is_err());
    assert!(DigitThreshold::new(1.01).is_err());
    assert!(DigitThreshold::new(f32::NAN).is_err());
    let snapshot = priced("2610").unwrap();
    let evaluator = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
        .with_digit_threshold(DigitThreshold::new(0.9).unwrap());
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[3] = DigitEvidence::new(0.85).unwrap();
    let decision = evaluator.evaluate(ORE, observation("2,610/SCU", &digits).unwrap());
    assert!(matches!(decision, PriceDecision::Ambiguous(values) if values.len() == 4));
}

#[test]
fn r_ocr_6_q_price__without_a_reference_keep_raw_prices_and_never_repair_for_ptu() {
    let live_listing = terminal_price("2610".parse().unwrap()).unwrap();
    for environment in [LIVE, UexEnvironment::Ptu] {
        let listing = (environment == UexEnvironment::Ptu).then_some(live_listing.clone());
        let snapshot = cached(environment, [goods(), kiosk()].into_iter().chain(listing));
        let evaluator =
            PriceCandidateEvaluator::new(&snapshot, environment, KIOSK, TradeSide::Sell);
        for (probability, expected) in [(0.8, 0.95), (0.79, 0.75)] {
            let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
            digits[1] = DigitEvidence::new(probability).unwrap();
            let proposal = evaluator
                .evaluate(ORE, observation("2,010/SCU", &digits).unwrap())
                .proposal()
                .unwrap();
            assert_eq!(proposal.value(), "2010".parse().unwrap());
            assert_eq!(proposal.confidence(), Confidence::new(expected).unwrap());
            assert_eq!(proposal.basis(), PriceBasis::AsRead);
            assert_eq!(proposal.reference(), None);
        }
    }
}

#[test]
fn r_ocr_6_q_price__average_uses_twice_the_band_only_without_a_terminal_price() {
    let listing = terminal_price("2010".parse().unwrap()).unwrap();
    let mut digits = [DigitEvidence::new(1.0).unwrap(); 4];
    digits[1] = DigitEvidence::new(0.61).unwrap();
    let assess = |environment, listing: Option<EndpointData>, percent| {
        let commodity = average(Some("2700".parse().unwrap()));
        let snapshot = cached(environment, [commodity, kiosk()].into_iter().chain(listing));
        PriceCandidateEvaluator::new(&snapshot, environment, KIOSK, TradeSide::Sell)
            .with_price_tolerance(Percent::whole(percent))
            .evaluate(ORE, observation("2,010/SCU", &digits).unwrap())
    };
    let average = assess(LIVE, None, 2).proposal().unwrap();
    assert_eq!(average.value(), "2610".parse().unwrap());
    assert_eq!(
        average.reference(),
        Some(PriceReferenceSource::CommodityAverage)
    );
    assert_eq!(average.basis(), PriceBasis::PriorOnly);
    assert!(!average.eligible_at(SendThreshold::default()));
    let terminal = assess(LIVE, Some(listing), 2).proposal().unwrap();
    assert_eq!(terminal.reference(), Some(PriceReferenceSource::Terminal));
    assert_eq!(terminal.value(), "2010".parse().unwrap());
    assert_eq!(
        assess(UexEnvironment::Ptu, None, 2)
            .proposal()
            .unwrap()
            .reference(),
        None
    );
}

#[test]
fn r_ocr_6_q_price__whole_price_boundaries_use_the_exact_distance_from_the_prior()
-> Result<(), proptest::test_runner::TestError<(u32, u32, u32)>> {
    let snapshot = priced("5000").unwrap();
    let digits = [DigitEvidence::new(1.0).unwrap(); 4];
    crate::support::property_runner().run(
        &(2000_u32..=7999, 0_u32..=30, 0_u32..=2),
        |(value, percent, magnitude)| {
            let token = match magnitude {
                1 if value % 10 == 0 => format!("{}.{:02}K/SCU", value / 1000, (value / 10) % 100),
                2 => format!("{},{:03}/SCU", value / 1000, value % 1000),
                _ => format!("{value}/SCU"),
            };
            let evidence = if token.contains('K') {
                &digits[..3]
            } else {
                digits.as_slice()
            };
            let result = PriceCandidateEvaluator::new(&snapshot, LIVE, KIOSK, TradeSide::Sell)
                .with_price_tolerance(Percent::whole(percent))
                .evaluate(ORE, observation(&token, evidence).unwrap());
            let price = result.proposal().unwrap();
            proptest::prop_assert_eq!(price.value().to_string(), value.to_string());
            proptest::prop_assert_eq!(
                price.comparison() == PriceMatch::WithinTolerance,
                value.abs_diff(5000) <= 50 * percent.min(25)
            );
            Ok(())
        },
    )
}
