// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Original card evidence is independent of working values and file availability.

#[path = "ocr_card_amounts.rs"]
mod amounts;
#[path = "ocr_card_sizes.rs"]
mod sizes;

use super::{activate, open_with, reply, request, settings, with_fields};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize};
use tallyline_ui::api::Catalogue;
use tallyline_workflows::api::model::{
    FieldMatch, NameDecision, OcrDraft, ReadingIssue, ShopChoice, ShopField, UiLanguage,
};

const OPEN: &str = "Show original cards";
const CLOSE: &str = "Hide original cards";
const PRICE: &str = "Price (aUEC/SCU) · 2,700.5";
const STOCK: &str = "Quantity (SCU) · 0";
const SIZES: &str = "Cargo sizes (SCU) · 8, 16, 24, 32";

pub(in super::super) fn originals(draft: &mut OcrDraft) -> Result<(), String> {
    with_fields(draft)?;
    let mut other = super::saved(draft.id)?;
    let cards = &mut draft.pages.first_mut().ok_or("page")?.cards;
    let card = cards.first_mut().ok_or("first")?;
    card.row.sizes = ShopField {
        value: Some(vec![
            ContainerSize::Scu8,
            ContainerSize::Scu16,
            ContainerSize::Scu24,
            ContainerSize::Scu32,
        ]),
        regions: card.row.price.regions.clone(),
    };
    card.row.commodity.value = NameDecision::Ambiguous(vec![CommodityId(42), CommodityId(60)]);
    card.choice = ShopChoice::Selected(CommodityId(42));
    with_fields(&mut other)?;
    let mut excluded = other
        .pages
        .pop()
        .ok_or("page")?
        .cards
        .pop()
        .ok_or("second")?;
    excluded.index = 4;
    excluded.numbers.card_index = 4;
    excluded.choice = ShopChoice::Excluded;
    excluded.row.commodity.value = NameDecision::Unmatched;
    excluded.numbers.quantity = FieldMatch::Missing;
    excluded.row.quantity = ShopField {
        value: Err(ReadingIssue::Missing),
        regions: Vec::new(),
    };
    cards.push(excluded);
    Ok(())
}

#[test]
fn card_history_preserves_gaps_exclusions_and_unknowns_without_opening_files() -> Result<(), String>
{
    let mut harness = open_with(originals)?;
    let button = harness.get_by_role_and_label(Role::Button, OPEN);
    assert_eq!(button.accesskit_node().data().is_expanded(), Some(false));
    assert!(harness.query_by_label(SIZES).is_none());
    activate(&mut harness, OPEN);
    let button = harness.get_by_role_and_label(Role::Button, CLOSE);
    assert_eq!(button.accesskit_node().data().is_expanded(), Some(true));
    harness.get_by_label("Original card 1 of 2");
    harness.get_by_label("Commodity · Selected UEX ID 42");
    harness.get_by_label(PRICE);
    harness.get_by_label(STOCK);
    harness.get_by_label(SIZES);
    activate(&mut harness, "Next original card");
    harness.get_by_label("Original card 2 of 2");
    harness.get_by_role_and_label(Role::Group, "Page 1 · Card 5");
    harness.get_by_label("Commodity · Excluded from comparison");
    harness.get_by_label("Quantity (SCU) · No reading");
    harness.get_by_label("Cargo sizes (SCU) · Uncertain");
    assert!(harness.query_by_label(STOCK).is_none());
    harness.get_by_label("Stock · 0 SCU");
    assert!(harness.get_by_label("Previous original card").is_focused());
    activate(&mut harness, "Previous original card");
    harness.get_by_label(SIZES);
    activate(&mut harness, "Next source page");
    assert!(harness.query_by_label(SIZES).is_none());
    assert!(harness.query_by_label(OPEN).is_none());
    activate(&mut harness, "Previous source page");
    harness.get_by_label(OPEN);
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn a_card_without_a_working_row_keeps_its_position_and_focus_in_german() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        originals(draft)?;
        draft.choices.clear();
        Ok(())
    })?;
    activate(&mut harness, OPEN);
    activate(&mut harness, "Next original card");
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let page = |card| {
        crate::translation::german(
            include_str!("../../../languages/de-DE/home.ftl"),
            "home-ocr_source",
            &[("first", "1"), ("second", card)],
        )
        .ok_or("position")
    };
    let catalogue = Catalogue::german().map_err(|error| error.to_string())?;
    let previous = catalogue.text("home.ocr_previous_card");
    assert!(harness.get_by_label(previous).is_focused());
    harness.get_by_role_and_label(Role::Group, &page("5")?);
    activate(&mut harness, previous);
    harness.get_by_role_and_label(Role::Group, &page("3")?);
    activate(&mut harness, catalogue.text("home.ocr_next_card"));
    activate(&mut harness, catalogue.text("home.ocr_hide_cards"));
    let show = catalogue.text("home.ocr_cards");
    assert!(harness.get_by_label(show).is_focused());
    activate(&mut harness, show);
    harness.get_by_role_and_label(Role::Group, &page("3")?);
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn original_sizes_have_a_keyboard_detail_without_replacing_the_working_stock() -> Result<(), String>
{
    let mut harness = open_with(originals)?;
    activate(&mut harness, OPEN);
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    harness.get_by_role_and_label(Role::Button, SIZES).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    let back = "Back to field";
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    activate(&mut harness, back);
    let field = harness.get_by_role_and_label(Role::Button, SIZES);
    crate::control_paint::assert_focused_visible(&harness, &field, SIZES)?;
    activate(&mut harness, "Next original card");
    assert!(harness.query_by_label(back).is_none());
    harness.get_by_label("Quantity (SCU) · No reading").focus();
    harness.run();
    harness
        .get_by_label("No image region is available for this field. Check the shop image below.");
    assert!(
        harness
            .query_by_role_and_label(Role::Label, "No reading")
            .is_none()
    );
    activate(&mut harness, CLOSE);
    assert!(harness.query_by_label(back).is_none());
    activate(&mut harness, "Stock · 0 SCU");
    harness.get_by_role_and_label(Role::Image, "Field detail");
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn original_field_focus_survives_the_pending_source_read() -> Result<(), String> {
    let mut harness = open_with(originals)?;
    activate(&mut harness, OPEN);
    let first = request(&mut harness, "Show masked page 1")?;
    harness.get_by_label(SIZES).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.get_by_label(SIZES).is_focused());
    let available = crate::texture_support::withheld(&harness.ctx);
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    harness.get_by_label("Both areas must be visible. The preview is unavailable on this device.");
    assert!(harness.get_by_label(SIZES).is_focused());
    available.store(true, std::sync::atomic::Ordering::Relaxed);
    harness.run();
    let field = harness.get_by_role_and_label(Role::Button, SIZES);
    crate::control_paint::assert_focused_visible(&harness, &field, SIZES)?;
    harness.get_by_role_and_label(Role::Image, "Field detail");
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn the_size_warning_tracks_the_local_terminal_without_adopting_sizes() -> Result<(), String> {
    use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
    use tallyline_reference_data::api::model::EndpointData;
    use tallyline_shared_kernel::api::model::UexEnvironment;
    use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};

    let limits = |maximum| {
        let terminal =
            crate::home::terminal(true).with_max_container_size(std::num::NonZeroU32::new(maximum));
        crate::age::cached_event(EndpointData::Terminals(vec![terminal]))
    };
    let mut harness = open_with(originals)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(limits(24)?);
    harness.run();
    activate(&mut harness, OPEN);
    let warning = "Check the sizes. The local terminal limit is 24 SCU.";
    harness.get_by_label(warning);
    let sizes = harness.get_by_label(SIZES);
    assert_eq!(sizes.accesskit_node().data().description(), Some(warning));
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());

    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, SIZES);
    assert_eq!(button.accesskit_node().data().description(), Some(warning));
    button.focus();
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.get_by_label(warning);

    for maximum in [32, 0] {
        harness.state_mut().shell.receive(limits(maximum)?);
        harness.run();
        harness.get_by_label(SIZES);
        assert!(
            harness
                .query_by_label_contains("Check the sizes.")
                .is_none()
        );
    }
    harness.state_mut().shell.receive(limits(24)?);
    harness.run();
    harness.get_by_label(warning);
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    harness.get_by_label(SIZES);
    assert!(harness.query_by_label(warning).is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}
