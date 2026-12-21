// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparisons of included size sets with the matching terminal prior.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

use super::support::{self, Fixed, Repository};
use std::num::NonZeroU8;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{
    AcceptedLocalPrior, AcceptedPriorContext, EndpointData, PricePrior, PriorProvenance,
    PriorReferenceSource, PriorValues, ReferenceSnapshot, TerminalPriors, UexEnvironment,
};
use tallyline_reporting::api::ReportingApplication;
use tallyline_reporting::api::model::{Deviation, ReportKey};
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, ReportId, SubmissionJobId, TerminalId, Timestamp, TradeSide,
};

const SMALL: ContainerSize = ContainerSize::Scu1;
const LARGE: ContainerSize = ContainerSize::Scu32;
const LIVE: UexEnvironment = UexEnvironment::Live;
const OBSERVED: Timestamp = Timestamp::from_seconds(900);
const NOW: Timestamp = Timestamp::from_seconds(1000);

fn values(sizes: Vec<ContainerSize>) -> Result<PriorValues, Box<dyn std::error::Error>> {
    Ok(PriorValues {
        price: "123.45".parse()?,
        stock: "0".parse()?,
        status: NonZeroU8::new(3),
        container_sizes: sizes,
    })
}

fn catalogue(sizes: Vec<ContainerSize>) -> Result<ReferenceSnapshot, Box<dyn std::error::Error>> {
    let prior = PricePrior::new(
        CommodityId(42),
        TradeSide::Buy,
        values(sizes)?,
        PriorProvenance {
            game_version: "4.10.2".to_owned(),
            modified_at: OBSERVED,
        },
    )?;
    let prices = TerminalPriors::new(TerminalId(11), vec![prior])?;
    Ok(support::catalogue::cached_snapshot(
        LIVE,
        vec![EndpointData::TerminalPriors(prices)],
    ))
}

#[test]
fn r_ui_10_q_cargo__only_included_sets_have_a_deviation_and_order_is_irrelevant()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let draft = app.create_from_reference(support::key()?, &support::snapshot(LIVE)?)?;
    let row = &draft.rows()[0];
    let snapshot = catalogue(vec![LARGE, SMALL, LARGE])?;
    let checks = app
        .manual_reviewer()
        .deviations(draft.key(), &snapshot, NOW)?;
    assert!(checks.cargo(row, None).is_none());
    assert!(checks.cargo(row, Some(&[])).is_none());
    let equal = checks.cargo(row, Some(&[SMALL, LARGE])).unwrap();
    assert_eq!(equal.row(), row.id());
    assert_eq!(equal.deviation(), Deviation::Equal);
    assert_eq!(equal.reference(), Some([LARGE, SMALL, LARGE].as_slice()));
    assert_eq!(equal.reference_age_millis(), Some(100_000));
    let different = checks.cargo(row, Some(&[SMALL])).unwrap();
    assert_eq!(different.deviation(), Deviation::Minor);
    assert_eq!(different.display_deviation(), Deviation::Minor);
    let observed = checks.observed_cargo(row.commodity(), &[SMALL]).unwrap();
    assert_eq!(observed.row(), row.commodity());
    assert_eq!(observed.deviation(), different.deviation());
    assert_eq!(observed.reference(), different.reference());
    assert!(checks.observed_cargo(row.commodity(), &[]).is_none());
    let empty = catalogue(Vec::new())?;
    let unknown = app
        .manual_reviewer()
        .deviations(draft.key(), &empty, NOW)?
        .cargo(row, Some(&[LARGE]))
        .unwrap();
    assert_eq!(unknown.deviation(), Deviation::NoReference);
    assert_eq!(unknown.reference(), None);
    assert_eq!(unknown.reference_age_millis(), None);
    Ok(())
}

fn accepted(sizes: Vec<ContainerSize>) -> Result<AcceptedLocalPrior, Box<dyn std::error::Error>> {
    let context = AcceptedPriorContext {
        report: ReportId(21),
        report_version: 3,
        submission: SubmissionJobId(91),
        environment: LIVE,
        terminal: TerminalId(11),
        side: TradeSide::Buy,
        game_version: "4.10.2".to_owned(),
        observed_at: Timestamp::from_seconds(980),
        accepted_at: Timestamp::from_seconds(990),
    };
    Ok(AcceptedLocalPrior::new(
        context.into(),
        CommodityId(42),
        values(sizes)?,
    )?)
}

#[test]
fn r_ui_10_q_cargo__omission_keeps_the_uex_set_and_its_own_age()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let draft = app.create_from_reference(support::key()?, &support::snapshot(LIVE)?)?;
    let row = &draft.rows()[0];
    let snapshot = catalogue(vec![LARGE])?.with_local_priors(&[accepted(Vec::new())?])?;
    let checks = app
        .manual_reviewer()
        .deviations(draft.key(), &snapshot, NOW)?;
    let result = checks.cargo(row, Some(&[SMALL])).unwrap();
    assert_eq!(result.reference_source(), Some(PriorReferenceSource::Uex));
    assert_eq!(result.reference_age_millis(), Some(100_000));
    assert_eq!(result.deviation(), Deviation::Minor);
    assert_eq!(
        checks
            .status(row, NonZeroU8::new(3).unwrap())
            .reference_age_millis(),
        Some(20_000)
    );
    let local = catalogue(vec![LARGE])?.with_local_priors(&[accepted(vec![SMALL])?])?;
    let current = app
        .manual_reviewer()
        .deviations(draft.key(), &local, NOW)?
        .cargo(row, Some(&[SMALL]))
        .unwrap();
    assert_eq!(
        current.reference_source(),
        Some(PriorReferenceSource::AcceptedLocal)
    );
    assert_eq!(current.reference_age_millis(), Some(20_000));
    assert_eq!(current.deviation(), Deviation::Equal);
    Ok(())
}

#[test]
fn r_ui_10_q_cargo__a_stale_set_changes_only_the_display_level_and_never_crosses_row_keys()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository::default(), Fixed);
    let draft = app.create_from_reference(support::key()?, &support::snapshot(LIVE)?)?;
    let row = &draft.rows()[0];
    let snapshot = catalogue(vec![LARGE])?;
    let reviewer = app.manual_reviewer();
    let boundary = 900 + 15 * 86_400;
    for (time, stale) in [(899, false), (boundary, false), (boundary + 1, true)] {
        let checks = reviewer.deviations(draft.key(), &snapshot, Timestamp::from_seconds(time))?;
        let result = checks.cargo(row, Some(&[SMALL])).unwrap();
        assert_eq!(result.deviation(), Deviation::Minor);
        assert_eq!(result.reference_outdated(), stale);
        assert_eq!(
            result.display_deviation(),
            if stale {
                Deviation::Equal
            } else {
                Deviation::Minor
            }
        );
        assert_eq!(result.reference_age_millis().is_none(), time < 900);
    }
    for key in [
        ReportKey::new(TerminalId(11), TradeSide::Sell, GameEnvironment::Live)?,
        ReportKey::new(TerminalId(12), TradeSide::Buy, GameEnvironment::Live)?,
    ] {
        let result = reviewer
            .deviations(key, &snapshot, NOW)?
            .cargo(row, Some(&[LARGE]))
            .unwrap();
        assert_eq!(result.deviation(), Deviation::NoReference);
    }
    assert!(
        snapshot
            .cargo_reference(TerminalId(11), CommodityId(41), TradeSide::Buy)
            .is_none()
    );
    let ptu =
        support::snapshot(UexEnvironment::Ptu)?.with_local_priors(&[accepted(vec![LARGE])?])?;
    assert!(
        ptu.cargo_reference(TerminalId(11), CommodityId(42), TradeSide::Buy)
            .is_none()
    );
    Ok(())
}

#[test]
fn r_ui_10_q_cargo__editor_and_single_row_choose_the_same_non_empty_sizes()
-> Result<(), Box<dyn std::error::Error>> {
    let terminal = TerminalId(11);
    let commodity = CommodityId(42);
    let side = TradeSide::Buy;
    let snapshot = catalogue(vec![LARGE])?;
    for (base, sizes, expected) in [
        (
            snapshot.clone(),
            Vec::new(),
            Some(PriorReferenceSource::Uex),
        ),
        (
            snapshot,
            vec![SMALL],
            Some(PriorReferenceSource::AcceptedLocal),
        ),
        (
            support::catalogue::cached_snapshot(LIVE, Vec::new()),
            vec![SMALL],
            Some(PriorReferenceSource::AcceptedLocal),
        ),
        (catalogue(Vec::new())?, Vec::new(), None),
        (support::snapshot(UexEnvironment::Ptu)?, vec![LARGE], None),
    ] {
        let data = base.with_local_priors(&[accepted(sizes)?])?;
        let rows = data.cargo_references(terminal, side);
        let selected = rows.get(&commodity).copied();
        assert_eq!(selected.map(|prior| prior.source()), expected);
        assert_eq!(selected, data.cargo_reference(terminal, commodity, side));
        assert!(data.cargo_references(TerminalId(12), side).is_empty());
        assert!(data.cargo_references(terminal, TradeSide::Sell).is_empty());
    }
    Ok(())
}
