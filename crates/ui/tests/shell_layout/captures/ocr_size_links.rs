// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved size selections stay bound to the exact masked page and card.

use super::{capture_id, cards, shop_paint};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{OcrDraft, OcrDraftError, OcrSource, ShopRegion, UiLanguage};

const SIZES: &str = "Container sizes for commodity 42 · 8, 16, 24, 32 SCU · Page 2 · Card 3";
const BACK: &str = "Back to field";

fn second_page(draft: &mut OcrDraft) -> Result<(), String> {
    super::with_fields(draft)?;
    let mut other = super::saved(draft.id)?;
    cards::originals(&mut other)?;
    let mut page = other.pages.pop().ok_or("size page")?;
    let card = page.cards.first_mut().ok_or("size card")?;
    let strip = [[250., 207.], [340., 207.], [340., 221.], [250., 221.]];
    card.row.sizes.regions = vec![ShopRegion::new(strip, None, [550, 300]).ok_or("size strip")?];
    draft.pages.get_mut(1).ok_or("second page")?.cards = page.cards;
    let row = draft.choices.get_mut(&CommodityId(42)).ok_or("commodity")?;
    let source = OcrSource {
        capture: capture_id(2),
        card: 2,
    };
    row.sources.push(source);
    row.sizes = Some(source);
    Ok(())
}

#[test]
fn the_size_detail_follows_the_page_through_a_language_change() -> Result<(), String> {
    let mut harness = super::open_with(second_page)?;
    let first = super::request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(super::reply(first)?);
    harness.run();
    harness.get_by_label("Price · 2,700.5 aUEC/SCU").focus();
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.get_by_role_and_label(Role::Button, SIZES).focus();
    harness.run();
    assert!(harness.query_by_label(BACK).is_none());
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    harness.key_press(Key::Space);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_panel_request().ok_or("second page")?;
    assert_eq!(request.key.capture, capture_id(2));
    shell.receive(super::reply(first)?);
    shell.receive(super::settings(UiLanguage::German));
    harness.run();
    let de = Catalogue::german().map_err(|error| error.to_string())?;
    let back = de.text("queue.shop_back");
    assert!(harness.query_by_label(back).is_none());
    harness.state_mut().shell.receive(super::reply(request)?);
    harness.run();
    shop_paint::texture(&harness, de.text("queue.shop_detail"))?;
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    super::activate(&mut harness, back);
    let home = include_str!("../../../languages/de-DE/home.ftl");
    let source =
        crate::translation::german(home, "home-ocr_source", &[("first", "2"), ("second", "3")])
            .ok_or("source")?;
    let label = crate::translation::german(
        home,
        "home-ocr_selected_sizes",
        &[
            ("commodity", "42"),
            ("sizes", "8, 16, 24, 32"),
            ("source", &source),
        ],
    )
    .ok_or("sizes")?;
    let sizes = harness.get_by_role_and_label(Role::Button, &label);
    crate::control_paint::assert_focused_visible(&harness, &sizes, &label)?;
    assert!(
        sizes
            .accesskit_node()
            .data()
            .description()
            .is_some_and(|text| text.contains(de.text("home.ocr_unassessed")))
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn a_failed_page_leaves_the_sizes_readable_and_a_retry_respects_new_focus() -> Result<(), String> {
    let mut harness = super::open_with(second_page)?;
    let request = super::request(&mut harness, SIZES)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrPanelsOpened {
            request,
            result: Err(OcrDraftError::Invalid),
        });
    harness.run();
    harness.get_by_label("Retry masked page 2");
    assert!(harness.query_by_label(BACK).is_none());
    let retry = super::request(&mut harness, SIZES)?;
    assert_ne!(request.ticket, retry.ticket);
    let price = "Price · 2,700.5 aUEC/SCU";
    harness.get_by_label(price).focus();
    harness.run();
    harness.state_mut().shell.receive(super::reply(retry)?);
    harness.run();
    assert!(harness.get_by_label(price).is_focused());
    assert!(harness.query_by_label(BACK).is_none());
    harness.get_by_label(SIZES).focus();
    harness.run();
    assert!(harness.get_by_label(SIZES).is_focused());
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.get_by_label(BACK).is_focused());
    harness.set_size(egui::vec2(1600., 2400.));
    harness.run();
    let texture = shop_paint::texture(&harness, "Shop with highlighted field")?;
    shop_paint::check_crop(&harness, texture, egui::vec2(250., 207.))?;
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn the_size_control_describes_both_confidence_and_the_terminal_limit() -> Result<(), String> {
    use std::num::NonZeroU32;
    use tallyline_reference_data::api::model::EndpointData;
    use tallyline_ui::api::model::GameWitnessView;

    let mut harness = super::open_with(second_page)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    let terminal = crate::home::terminal(true).with_max_container_size(NonZeroU32::new(24));
    shell.receive(crate::age::cached_event(EndpointData::Terminals(vec![
        terminal,
    ]))?);
    harness.run();
    let target = harness.get_by_role_and_label(Role::Button, SIZES);
    let warning = "Check the sizes. The local terminal limit is 24 SCU.";
    harness.get_by_label(warning);
    let text = target
        .accesskit_node()
        .data()
        .description()
        .ok_or("size description")?;
    assert!(text.contains(warning), "{text}");
    assert!(
        text.contains("Recognition confidence not assessed."),
        "{text}"
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn a_missing_size_region_never_displays_the_price_crop_in_its_place() -> Result<(), String> {
    let mut harness = super::open_with(|draft| {
        cards::originals(draft)?;
        let card = draft
            .pages
            .first_mut()
            .and_then(|page| page.cards.first_mut())
            .ok_or("card")?;
        card.row.sizes.regions.clear();
        let row = draft.choices.get_mut(&CommodityId(42)).ok_or("row")?;
        row.sizes = row.stock.ok_or("stock")?.source;
        Ok(())
    })?;
    let request = super::request(&mut harness, "Price · 2,700.5 aUEC/SCU")?;
    harness.state_mut().shell.receive(super::reply(request)?);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    let label = "Container sizes for commodity 42 · 8, 16, 24, 32 SCU · Page 1 · Card 3";
    harness.get_by_label(label).focus();
    harness.run();
    harness
        .get_by_label("No image region is available for this field. Check the shop image below.");
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn a_manual_status_does_not_keep_the_previous_size_detail() -> Result<(), String> {
    let mut harness = super::open_with(|draft| {
        second_page(draft)?;
        let row = draft.choices.get_mut(&CommodityId(42)).ok_or("commodity")?;
        row.status = std::num::NonZeroU8::new(1);
        Ok(())
    })?;
    let request = super::request(&mut harness, SIZES)?;
    harness.state_mut().shell.receive(super::reply(request)?);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.get_by_label("Status · 1").focus();
    harness.run();
    assert!(harness.get_by_label("Status · 1").is_focused());
    assert!(harness.query_by_label(BACK).is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    harness.get_by_label(SIZES).focus();
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}
