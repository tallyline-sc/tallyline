// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit source jumps across saved pages.

use super::{activate, capture_id, open_with, reply, request, with_fields};
use egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrDraft, OcrSource};

const PRICE: &str = "Price · 2,700.5 aUEC/SCU";
const STOCK: &str = "Stock · 0 SCU";
const BACK: &str = "Back to field";

fn two_sources(draft: &mut OcrDraft) -> Result<(), String> {
    with_fields(draft)?;
    let mut second = super::saved(draft.id)?;
    with_fields(&mut second)?;
    let page = draft.pages.get_mut(1).ok_or("second page")?;
    page.cards = second.pages.pop().ok_or("second card")?.cards;
    let choices = draft.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    let stock = OcrSource {
        capture: capture_id(2),
        card: 2,
    };
    choices.stock.as_mut().ok_or("stock")?.source = Some(stock);
    choices.sources.push(stock);
    Ok(())
}

#[test]
fn activating_stock_opens_the_right_page_and_returns_to_the_field() -> Result<(), String> {
    let mut harness = open_with(two_sources)?;
    harness.get_by_role_and_label(Role::Button, STOCK).focus();
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    harness.key_press(Key::Enter);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let stock = shell.take_ocr_panel_request().ok_or("stock source")?;
    assert_eq!(stock.key.capture, capture_id(2));
    assert!(shell.take_ocr_panel_request().is_none());
    shell.receive(reply(stock)?);
    harness.run();
    harness.get_by_label("Source page 2 of 2");
    harness.get_by_role_and_label(Role::Image, "Field detail");
    let back = harness.get_by_role_and_label(Role::Button, BACK);
    crate::control_paint::assert_focused_visible(&harness, &back, BACK)?;
    activate(&mut harness, BACK);
    let field = harness.get_by_role_and_label(Role::Button, STOCK);
    crate::control_paint::assert_focused_visible(&harness, &field, STOCK)?;
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn changing_sources_ignores_late_answers_with_the_same_card_number() -> Result<(), String> {
    let mut harness = open_with(two_sources)?;
    let stock = request(&mut harness, STOCK)?;
    activate(&mut harness, PRICE);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    shell.receive(reply(stock)?);
    let price = shell.take_ocr_panel_request().ok_or("latest source")?;
    assert_eq!(price.key.capture, capture_id(1));
    assert_ne!(price.ticket, stock.ticket);
    harness.state_mut().shell.receive(reply(stock)?);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    harness.state_mut().shell.receive(reply(price)?);
    harness.run();
    harness.get_by_label("Source page 1 of 2");
    harness.get_by_role_and_label(Role::Image, "Field detail");
    activate(&mut harness, BACK);
    assert!(harness.get_by_label(PRICE).is_focused());
    Ok(())
}

#[test]
fn repeated_activation_shares_the_pending_read_and_respects_new_focus() -> Result<(), String> {
    let mut harness = open_with(two_sources)?;
    let stock = request(&mut harness, STOCK)?;
    activate(&mut harness, STOCK);
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    harness.get_by_label(PRICE).focus();
    harness.run();
    harness.state_mut().shell.receive(reply(stock)?);
    harness.run();
    assert!(harness.get_by_label(PRICE).is_focused());
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn changing_commodity_abandons_a_pending_field_jump() -> Result<(), String> {
    let mut harness = open_with(two_sources)?;
    let stock = request(&mut harness, STOCK)?;
    activate(&mut harness, "Next commodity");
    harness.state_mut().shell.receive(reply(stock)?);
    harness.run();
    harness.get_by_label("Show masked page 2");
    assert!(harness.query_by_label(BACK).is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}
