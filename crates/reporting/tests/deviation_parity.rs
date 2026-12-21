// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deviation policy for observed candidates and manually edited fields.

#[path = "deviation_parity/average.rs"]
mod average;
#[path = "deviation_parity/cargo.rs"]
mod cargo;
mod support;

#[path = "../../recognition/tests/support/tone.rs"]
mod tone;

use support::{Fixed, Repository};
use tallyline_recognition::api as recognition;
use tallyline_recognition::api::model::{
    DecimalPrices, DigitEvidence, NumericReading, PriceBasis, PriceDecision, PriceGeometry,
    PriceMatch, PriceObservation, RawField, TextSize,
};
use tallyline_reference_data::api::model::{
    Commodity, CommodityAverages, EndpointData, UexEnvironment,
};
use tallyline_reporting::api::model::{Deviation, NumericBlock, ReviewField};
use tallyline_reporting::api::{ManualEdit, ReportingApplication, RepositoryError};
use tallyline_shared_kernel::api::model::{Percent, Timestamp};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_4_r_val_2_q_manual__observations_and_manual_edits_use_the_same_unlowered_deviations()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let reference = support::snapshot(UexEnvironment::Live)?;
    let draft = app.create_from_reference(support::key()?, &reference)?;
    let [row] = draft.rows() else {
        return Err("expected one known commodity".into());
    };
    let entered = app.edit_batch(
        draft.id(),
        draft.version(),
        &[
            ManualEdit::Price(row.id(), Some("3237".parse()?)),
            ManualEdit::Stock(row.id(), Some("17".parse()?)),
            ManualEdit::Status(row.id(), std::num::NonZeroU8::new(3)),
        ],
        &reference,
    )?;
    let manual = app.reassess_report(entered.clone(), &reference)?;
    let literal = RawField::Read("3,237".to_owned());
    let NumericReading::Candidates {
        raw: Some(price),
        substituted: None,
        ..
    } = recognition::parse_price_text(&literal, DecimalPrices::WholeOnly)
    else {
        return Err("expected one literal price".into());
    };
    let reviewer = app.manual_reviewer();
    let at = Timestamp::from_seconds(1000);
    let assessor = reviewer.deviations(draft.key(), &reference, at)?;
    let observed = assessor.price(row, price);
    assert_eq!(observed.deviation(), Some(Deviation::Major));
    assert_eq!(observed.reference(), Some("123.45".parse()?));
    assert_eq!(observed.reference_age_millis(), Some(100_000));
    assert_eq!(manual.prices(), [observed]);
    let NumericReading::Candidates {
        raw: Some(quantity),
        substituted: None,
        ..
    } = recognition::parse_quantity_text(&RawField::Read("17".to_owned()))
    else {
        return Err("expected one literal quantity".into());
    };
    let stock = assessor.stock(row, quantity);
    assert_eq!(stock.deviation(), Some(Deviation::Major));
    assert_eq!(stock.reference(), Some("0".parse()?));
    assert_eq!(stock.reference_age_millis(), Some(100_000));
    assert_eq!(manual.stocks(), [stock]);

    let status = assessor.status(row, std::num::NonZeroU8::new(3).ok_or("status")?);
    assert_eq!(status.deviation(), Deviation::Equal);
    assert_eq!(status.reference_age_millis(), Some(100_000));
    assert_eq!(manual.statuses(), [status]);
    let blockers = manual
        .numeric_readiness()
        .expect_err("major deviations need approval");
    assert_eq!(blockers.len(), 2);
    for field in [ReviewField::Price(row.id()), ReviewField::Stock(row.id())] {
        assert!(blockers.contains(&NumericBlock::NeedsConfirmation(field)));
    }
    assert_eq!(app.drafts()?, [entered]);

    let ptu = support::snapshot(UexEnvironment::Ptu)?;
    assert!(matches!(
        reviewer.deviations(draft.key(), &ptu, at),
        Err(RepositoryError::Invalid)
    ));
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_4_r_val_2_q_manual__comparing_a_substitution_never_edits_or_approves_the_draft()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let reference = support::snapshot(UexEnvironment::Live)?;
    let draft = app.create_from_reference(support::key()?, &reference)?;
    let [row] = draft.rows() else {
        return Err("expected one known commodity".into());
    };
    let entered = app.edit(
        draft.id(),
        draft.version(),
        ManualEdit::Price(row.id(), Some("123.45".parse()?)),
        &reference,
    )?;
    let reading =
        recognition::parse_price_text(&RawField::Read("I30".to_owned()), DecimalPrices::WholeOnly);
    let NumericReading::Candidates {
        raw: None,
        substituted: Some(price),
        confusable_positions,
    } = reading
    else {
        return Err("expected an uncertain substituted price".into());
    };
    assert_eq!(confusable_positions, [0]);
    assert_eq!(price, "130".parse()?);
    let now = Timestamp::from_seconds(1000);
    let default = app
        .manual_reviewer()
        .deviations(draft.key(), &reference, now)?;
    let proposed = default.price(row, price);
    assert_eq!(proposed.deviation(), Some(Deviation::Minor));
    app.set_price_tolerance_override(Some(Percent::whole(1)));
    let strict = app
        .manual_reviewer()
        .deviations(draft.key(), &reference, now)?;
    assert_eq!(strict.price(row, price).deviation(), Some(Deviation::Major));
    assert_eq!(default.price(row, price), proposed);
    assert_eq!(app.drafts()?, [entered]);
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_6_q_price__every_in_band_proposal_agrees_with_manual_deviation_review()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let live = UexEnvironment::Live;
    let terminal = support::snapshot(live)?;
    let key = support::key()?;
    let draft = app.create_from_reference(key, &terminal)?;
    let [row] = draft.rows() else {
        return Err("expected one known commodity".into());
    };
    let average = support::catalogue::cached_snapshot(
        live,
        vec![
            EndpointData::Terminals(vec![
                terminal
                    .terminal(key.terminal())
                    .ok_or("missing terminal")?
                    .clone(),
            ]),
            EndpointData::Commodities(vec![Commodity::new(
                row.commodity(),
                "Gold",
                "GOLD",
                true,
                CommodityAverages::new(Some("80".parse()?), Some("40".parse()?)),
            )]),
        ],
    );
    for reference in [&terminal, &average] {
        let mut saw_repair = false;
        for percent in [1, 20, 25, 30] {
            let tolerance = Percent::whole(percent);
            app.set_price_tolerance_override(Some(tolerance));
            let assessor =
                app.manual_reviewer()
                    .deviations(key, reference, Timestamp::from_seconds(1000))?;
            let evaluator = recognition::PriceCandidateEvaluator::new(
                reference,
                live,
                key.terminal(),
                key.side(),
            )
            .with_price_tolerance(tolerance);
            saw_repair |= compare_price_range(&evaluator, &assessor, row)?;
        }
        assert!(saw_repair);
    }
    assert_eq!(app.drafts()?, [draft]);
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_val_2a_q_ocr__price_repair_and_review_share_the_live_average_and_never_approve_an_uncertain_digit()
-> Result<(), Box<dyn std::error::Error>> {
    average::check_bands()
}

fn compare_price_range(
    evaluator: &recognition::PriceCandidateEvaluator<'_>,
    assessor: &tallyline_reporting::api::DeviationAssessor<'_>,
    row: &tallyline_reporting::api::model::ReportRow,
) -> Result<bool, Box<dyn std::error::Error>> {
    let mut saw_repair = false;
    let geometry = PriceGeometry {
        currency: 0..10,
        first_character: 10..14,
    };
    let strong = DigitEvidence::new(1.0).ok_or("strong digit")?;
    let weak = DigitEvidence::new(0.79).ok_or("weak digit")?;
    let (_, profile, reference) = tone::reference_profile().ok_or("tone reference")?;
    let tone = profile.assess(reference);
    for number in 10..=199 {
        let text = number.to_string();
        let token = format!("{text}/SCU");
        for position in 0..=text.len() {
            let mut digits = vec![strong; text.len()];
            if let Some(digit) = digits.get_mut(position) {
                *digit = weak;
            }
            let decision = evaluator.evaluate(
                row.commodity(),
                PriceObservation {
                    tone,
                    token: &token,
                    digits: &digits,
                    decimals: DecimalPrices::WholeOnly,
                    geometry: Some(&geometry),
                    size: TextSize::Normal,
                },
            );
            saw_repair |= check_decision(decision, assessor, row)?;
        }
    }
    Ok(saw_repair)
}

fn check_decision(
    decision: PriceDecision,
    assessor: &tallyline_reporting::api::DeviationAssessor<'_>,
    row: &tallyline_reporting::api::model::ReportRow,
) -> Result<bool, Box<dyn std::error::Error>> {
    if let PriceDecision::Ambiguous(alternatives) = &decision {
        for value in alternatives {
            assert!(matches!(
                assessor.price(row, *value).deviation(),
                Some(Deviation::Equal | Deviation::Minor | Deviation::NoReference)
            ));
        }
        return Ok(false);
    }
    let proposal = decision.proposal().ok_or("expected numeric proposal")?;
    let manual = assessor.price(row, proposal.value());
    assert!(manual.unavailable().is_none());
    assert_eq!(manual.reference_source(), proposal.reference());
    assert_ne!(proposal.comparison(), PriceMatch::NoReference);
    assert_eq!(
        proposal.comparison() == PriceMatch::WithinTolerance,
        manual.deviation() != Some(Deviation::Major)
    );
    Ok(proposal.basis() == PriceBasis::PriorOnly)
}
