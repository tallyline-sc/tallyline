// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference cues on local choices without a report or confirmation.

#[path = "deviation_navigation.rs"]
mod navigation;

use super::{PIN, activate, read, request};
use crate::Fixture;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::model::{Commodity, CommodityAverages, EndpointData};
use tallyline_shared_kernel::api::model::{
    CommodityId, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};

const PRICE: &str = "Working price · Agricium (42) (aUEC/SCU)";
const STOCK: &str = "Working stock · Agricium (42) (SCU)";
const FIRST: &str = "Choose · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU";
const SECOND: &str = "Choose · Image 2 · Agricium (42) · Price · 9,300 aUEC/SCU";
const ZERO: &str = "Choose · Image 2 · Agricium (42) · Stock · 0 SCU";

pub(super) fn describe(harness: &Harness<'_, Fixture>, field: &str) -> Option<String> {
    harness
        .get_by_role_and_label(egui::Role::TextInput, field)
        .accesskit_node()
        .data()
        .description()
        .map(str::to_owned)
}

fn preview(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    read(harness, "¤9,200/SCU")?;
    activate(harness, PIN);
    activate(harness, "Next image");
    read(harness, "¤9,300/SCU")?;
    let result = request(harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    Ok(())
}

#[test]
fn the_average_has_a_double_band_but_no_terminal_age_or_quantity()
-> Result<(), Box<dyn std::error::Error>> {
    let goods = EndpointData::Commodities(vec![Commodity::new(
        CommodityId(42),
        "Agricium",
        "AGRI",
        true,
        CommodityAverages::new(Some("6150".parse()?), None),
    )]);
    let mut harness = super::super::pair_with(egui::vec2(800., 640.), goods)?;
    preview(&mut harness)?;
    assert!(describe(&harness, PRICE).is_none());
    activate(&mut harness, FIRST);
    let first = describe(&harness, PRICE).ok_or("missing price comparison")?;
    assert!(first.contains("Commodity average: 6,150"), "{first}");
    assert!(first.contains("No terminal reference"));
    assert!(!first.contains("Difference"));
    assert!(!first.contains("age at review"));
    harness.get_by_label("No terminal reference");
    activate(&mut harness, SECOND);
    let second = describe(&harness, PRICE).ok_or("missing corrected comparison")?;
    assert!(second.contains("Major deviation"));
    assert!(second.contains("Difference"));
    assert!(!second.contains("age at review"));
    let selected =
        harness.get_by_label("Clear selection · Image 2 · Agricium (42) · Price · 9,300 aUEC/SCU");
    assert!(selected.is_focused());
    assert_eq!(
        selected.accesskit_node().data().description(),
        Some(second.as_str())
    );
    assert_eq!(
        selected.accesskit_node().data().live(),
        Some(egui::accesskit::Live::Polite)
    );
    assert!(
        harness
            .get_by_label(FIRST)
            .accesskit_node()
            .data()
            .description()
            .is_none()
    );
    harness.get_by_label("Major deviation");
    harness.get_by_label("Twice this tolerance applies to a commodity average.");
    activate(&mut harness, ZERO);
    assert_eq!(
        describe(&harness, STOCK).as_deref(),
        Some("No reference value")
    );
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

fn terminal() -> Result<BackgroundEvent, Box<dyn std::error::Error>> {
    use tallyline_reference_data::api::model::{
        PricePrior, PriorProvenance, PriorValues, TerminalPriors,
    };
    let prior = PricePrior::new(
        CommodityId(42),
        TradeSide::Buy,
        PriorValues {
            price: "8000".parse()?,
            stock: "10".parse()?,
            status: None,
            container_sizes: vec![],
        },
        PriorProvenance {
            game_version: "4.10.2".to_owned(),
            modified_at: Timestamp::from_seconds(90),
        },
    )?;
    Ok(crate::age::cached_references(vec![
        EndpointData::Terminals(vec![super::super::recovery::orbituary()]),
        super::super::super::commodity_list(),
        EndpointData::TerminalPriors(TerminalPriors::new(TerminalId(3), vec![prior])?),
    ])?)
}

#[test]
fn the_current_mapping_and_stock_bands_apply_even_after_hiding_the_same_comparison()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
    use tallyline_reporting::api::model::StockSettings;
    use tallyline_shared_kernel::api::model::Percent;
    use tallyline_workflows::api::model::{AppSettings, Theme};

    let mut harness = super::pair(egui::vec2(800., 640.))?;
    harness.state_mut().shell.receive(terminal()?);
    preview(&mut harness)?;
    activate(&mut harness, FIRST);
    activate(&mut harness, ZERO);
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 2");
    let price = describe(&harness, PRICE).ok_or("missing price")?;
    assert!(price.contains("UEX reference: 8,000"), "{price}");
    assert!(price.contains("age at review"));
    assert!(price.contains("+1,200"));
    assert!(price.contains("+15.00%"), "{price}");
    let stock = describe(&harness, STOCK).ok_or("missing stock")?;
    assert!(stock.contains("UEX reference: 10"));
    assert!(stock.contains("Within tolerance"));
    activate(&mut harness, "Hide combined readings");
    let settings = StockSettings::new(Percent::whole(10), "8".parse()?).unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false).with_stock_settings(settings),
        ));
    harness.run();
    activate(&mut harness, super::PREVIEW);
    assert_eq!(describe(&harness, PRICE), Some(price.clone()));
    assert!(
        describe(&harness, STOCK)
            .unwrap()
            .contains("Major deviation")
    );
    harness.get_by_label("Effective tolerance: 10% and 8 SCU");
    harness.get_by_label("Working values · Major deviations 1 · Minor deviations 1");

    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Working values ·")
            .is_none()
    );
    for field in [PRICE, STOCK] {
        assert_eq!(
            describe(&harness, field).as_deref(),
            Some("There is no current comparison for this terminal.")
        );
    }
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    assert_eq!(describe(&harness, PRICE), Some(price));
    harness.state_mut().shell.receive(terminal()?);
    harness.run();
    assert!(harness.query_by_label(PRICE).is_none());
    Ok(())
}

#[test]
fn an_accepted_local_value_keeps_its_source_and_observation_age_for_both_fields()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_reference_data::api::model::{
        AcceptedLocalPrior, AcceptedPriorContext, PriorValues,
    };
    use tallyline_shared_kernel::api::model::{ReportId, SubmissionJobId};

    let local = AcceptedLocalPrior::new(
        std::sync::Arc::new(AcceptedPriorContext {
            report: ReportId(9),
            report_version: 10,
            submission: SubmissionJobId(3),
            environment: UexEnvironment::Live,
            terminal: TerminalId(3),
            side: TradeSide::Buy,
            game_version: "4.10.2".to_owned(),
            observed_at: Timestamp::from_seconds(95),
            accepted_at: Timestamp::from_seconds(110),
        }),
        CommodityId(42),
        PriorValues {
            price: "8400".parse()?,
            stock: "17".parse()?,
            status: std::num::NonZeroU8::new(4),
            container_sizes: vec![],
        },
    )?;
    let BackgroundEvent::ReferenceUpdated {
        live,
        ptu,
        observed_at,
    } = terminal()?
    else {
        return Err("missing references".into());
    };
    let mut harness = super::pair(egui::vec2(800., 640.))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ReferenceUpdated {
            live: live.with_local_priors(&[local])?,
            ptu,
            observed_at,
        });
    preview(&mut harness)?;
    activate(&mut harness, FIRST);
    activate(&mut harness, ZERO);
    for (field, amount) in [(PRICE, "8,400"), (STOCK, "17")] {
        let text = describe(&harness, field).ok_or("missing accepted reference")?;
        assert!(
            text.contains(&format!("Your accepted report: {amount}")),
            "{text}"
        );
        assert!(text.contains("age at review: 25 seconds"), "{text}");
        assert!(!text.contains("UEX reference"));
    }
    Ok(())
}
