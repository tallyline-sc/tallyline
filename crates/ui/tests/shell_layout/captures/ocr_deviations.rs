// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local reference checks on saved decisions and keyboard traversal across commodities.

#[path = "ocr_corrections.rs"]
mod corrections;
#[path = "ocr_field_checks.rs"]
mod field_checks;
#[path = "ocr_price_prompt.rs"]
mod price_prompt;
#[path = "ocr_selection.rs"]
mod selection;
#[path = "ocr_size_reference.rs"]
mod size_reference;
#[path = "ocr_status.rs"]
mod status;
#[path = "ocr_stock_prompt.rs"]
mod stock_prompt;

use super::{activate, open_with, with_fields};
use crate::Fixture;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::{
    EndpointData, PricePrior, PriorProvenance, PriorValues, TerminalPriors,
};
use tallyline_shared_kernel::api::model::{
    CommodityId, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::OcrField;

const NOW: Timestamp = Timestamp::from_seconds(150);
const PRICE: &str = "Price · 2,700.5 aUEC/SCU";
const STOCK: &str = "Stock · 0 SCU";
const SECOND: &str = "Price · 1,200 aUEC/SCU";
const TOTAL: &str = "Working values · Major deviations 1 · Minor deviations 2";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn references(price: &str) -> Result<BackgroundEvent> {
    references_with_stock(price, "10")
}

fn references_with_stock(price: &str, stock: &str) -> Result<BackgroundEvent> {
    let mut priors = Vec::new();
    for (id, price) in [(42, price), (43, "1000")] {
        priors.push(PricePrior::new(
            CommodityId(id),
            TradeSide::Buy,
            PriorValues {
                price: price.parse()?,
                stock: stock.parse()?,
                status: None,
                container_sizes: vec![tallyline_shared_kernel::api::model::ContainerSize::Scu8],
            },
            PriorProvenance {
                game_version: "4.10.2".to_owned(),
                modified_at: Timestamp::from_seconds(90),
            },
        )?);
    }
    let priors = TerminalPriors::new(TerminalId(11), priors)?;
    Ok(crate::age::cached_event(EndpointData::TerminalPriors(
        priors,
    ))?)
}

fn reviewing() -> Result<Harness<'static, Fixture>> {
    let mut harness = open_with(|draft| {
        with_fields(draft)?;
        draft.choices.get_mut(&CommodityId(43)).ok_or("row")?.price = Some(OcrField {
            value: "1200".parse().map_err(|error| format!("{error:?}"))?,
            source: None,
        });
        Ok(())
    })?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(references("1000")?);
    harness.run();
    Ok(harness)
}

fn check(harness: &mut Harness<'_, Fixture>) -> Result<BackgroundEvent> {
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_comparison().ok_or("missing comparison")?;
    assert!(shell.take_ocr_comparison().is_none());
    Ok(request.assess(NOW))
}

#[test]
fn shortcuts_follow_screen_order_without_loading_images() -> Result<()> {
    let mut harness = reviewing()?;
    let reply = check(&mut harness)?;
    harness.state_mut().shell.receive(reply);
    harness.run();
    harness.get_by_label(TOTAL);
    harness.get_by_label(
        "Price and stock · Compared 3 · No comparable reference 0 · Inconclusive 0 · Unset 1",
    );
    let price = harness.get_by_label(PRICE);
    let text = price
        .accesskit_node()
        .data()
        .description()
        .ok_or("price")?
        .to_owned();
    assert!(text.contains("Page 1 · Card 3"), "{text}");
    assert!(text.contains("Major deviation"), "{text}");
    assert!(text.contains("UEX reference: 1,000"), "{text}");
    for (label, id) in [(PRICE, 42), (STOCK, 42), (SECOND, 43), (PRICE, 42)] {
        harness.key_press(Key::F8);
        harness.run();
        let target = harness.get_by_label(label);
        crate::control_paint::assert_focused_visible(&harness, &target, label)?;
        let description = target
            .accesskit_node()
            .data()
            .description()
            .ok_or("commodity identity")?;
        assert!(
            description.contains(&format!("Commodity · UEX ID {id}")),
            "{description}"
        );
    }
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F8);
    harness.run();
    assert!(harness.get_by_label(SECOND).is_focused());
    harness.get_by_label("Entered manually");
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    assert!(shell.take_ocr_comparison().is_none());
    assert!(shell.take_submission_command().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn a_new_catalogue_invalidates_the_result_and_a_remap_disables_it() -> Result<()> {
    let mut harness = reviewing()?;
    let old = check(&mut harness)?;
    harness.state_mut().shell.receive(references("2700.5")?);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_comparison().is_none());
    harness.state_mut().shell.receive(old);
    let current = check(&mut harness)?;
    harness.run();
    assert!(harness.query_by_label(TOTAL).is_none());
    harness.state_mut().shell.receive(current);
    harness.run();
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 2");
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
    harness.get_by_label("There is no current comparison for this terminal.");
    harness.get_by_label(PRICE);
    assert!(harness.state_mut().shell.take_ocr_comparison().is_none());
    Ok(())
}

#[test]
fn an_unavailable_worker_requires_an_explicit_retry() -> Result<()> {
    let mut harness = reviewing()?;
    let request = harness
        .state_mut()
        .shell
        .take_ocr_comparison()
        .ok_or("check")?;
    let ticket = request.ticket();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrCompared {
            ticket,
            result: None,
        });
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_comparison().is_none());
    activate(&mut harness, "Review latest saved values");
    let fresh = check(&mut harness)?;
    harness.state_mut().shell.receive(request.assess(NOW));
    harness.run();
    assert!(harness.query_by_label(TOTAL).is_none());
    harness.state_mut().shell.receive(fresh);
    harness.run();
    harness.get_by_label(TOTAL);
    Ok(())
}

#[test]
fn the_latest_source_waits_for_the_check_and_precedes_a_refresh() -> Result<()> {
    let mut harness = reviewing()?;
    let old = check(&mut harness)?;
    activate(&mut harness, PRICE);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    shell.receive(references("2700.5")?);
    shell.receive(old);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_comparison().is_none());
    let request = shell.take_ocr_panel_request().ok_or("source")?;
    assert!(shell.take_ocr_comparison().is_none());
    shell.receive(super::reply(request)?);
    let current = check(&mut harness)?;
    harness.state_mut().shell.receive(current);
    harness.run();
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 2");
    harness.get_by_label("Back to field");
    Ok(())
}

#[test]
fn no_reference_must_not_look_like_a_successful_zero_count() -> Result<()> {
    let mut harness = reviewing()?;
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_event(EndpointData::Commodities(
            Vec::new(),
        ))?);
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Working values ·")
            .is_none()
    );
    harness.get_by_label("There is no current comparison for this terminal.");
    harness.get_by_label(PRICE);
    harness.get_by_label(
        "Price and stock · Compared 0 · No comparable reference 3 · Inconclusive 0 · Unset 1",
    );
    Ok(())
}
