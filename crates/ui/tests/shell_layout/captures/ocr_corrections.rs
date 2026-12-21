// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual changes to saved amounts require an explicit local save.

use super::super::{UiLanguage, page, saved, settings};
use super::{NOW, PRICE, Result, STOCK, TOTAL, activate, check, open_with, reviewing, with_fields};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

const EDIT: &str = "Edit price for commodity 42";
const PRICE_INPUT: &str = "Price for commodity 42 (aUEC/SCU)";
const SAVE: &str = "Save working value";
const CLEAR: &str = "Clear working value";

#[test]
fn typing_a_price_holds_the_row_and_requires_a_valid_changed_amount() -> Result<()> {
    let mut harness = reviewing()?;
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(TOTAL);
    activate(&mut harness, EDIT);
    let price = harness.get_by_role_and_label(Role::TextInput, PRICE_INPUT);
    assert!(price.is_focused());
    assert_eq!(price.accesskit_node().value().as_deref(), Some("2700.5"));
    assert!(harness.query_by_label(TOTAL).is_none());
    assert!(
        harness
            .query_by_label("Confirm price for commodity 42")
            .is_none()
    );
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    assert!(!harness.get_by_label(SAVE).accesskit_node().is_busy());
    assert!(
        harness
            .get_by_label("Close OCR draft 31")
            .accesskit_node()
            .is_disabled()
    );
    price.set_text_value_accesskit("0");
    harness.run();
    harness.get_by_label("Invalid price for commodity 42. Enter an amount greater than zero.");
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    assert!(!harness.get_by_label(SAVE).accesskit_node().is_busy());
    harness.key_press(Key::F8);
    harness.run();
    harness
        .get_by_label(PRICE_INPUT)
        .set_text_value_accesskit("123.75");
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, SAVE);
    let command = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("save")?;
    let id = CommodityId(42);
    assert!(
        matches!(command.decision(), OcrDecision::CorrectPrice(row, Some(value))
        if row == id && value.to_string() == "123.75")
    );
    harness.run();
    assert!(harness.get_by_label(SAVE).accesskit_node().is_busy());
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: command.ticket,
            checked: NOW,
            result: Err(OcrDraftError::Conflict),
        });
    harness.run();
    let price = harness.get_by_label(PRICE_INPUT);
    assert_eq!(price.accesskit_node().value().as_deref(), Some("123.75"));
    assert!(harness.get_by_label(SAVE).is_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.get_by_label(EDIT).is_focused());
    harness.get_by_label(PRICE);
    harness.get_by_label(TOTAL);
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn clearing_zero_stock_keeps_the_price_and_restores_the_edit_button_after_saving() -> Result<()> {
    let mut harness = open_with(with_fields)?;
    harness.get_by_label(STOCK);
    let edit = "Edit stock for commodity 42";
    activate(&mut harness, edit);
    let stock = harness.get_by_role_and_label(Role::TextInput, "Stock for commodity 42 (SCU)");
    assert_eq!(stock.accesskit_node().value().as_deref(), Some("0"));
    stock.set_text_value_accesskit("");
    harness.run();
    assert!(harness.query_by_label(SAVE).is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, CLEAR);
    let command = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("clear")?;
    assert!(matches!(
        command.decision(),
        OcrDecision::CorrectStock(CommodityId(42), None)
    ));
    let mut updated = saved(command.shown.id)?;
    updated.pages.push(page(2)?);
    with_fields(&mut updated)?;
    updated
        .decide(&command.shown, command.decision(), NOW, || {
            Err(OcrDraftError::Invalid)
        })
        .map_err(|error| format!("{error:?}"))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: command.ticket,
            checked: NOW,
            result: Ok(updated),
        });
    harness.run();
    assert!(harness.get_by_label(edit).is_focused());
    harness.get_by_label("Stock · No value selected");
    harness.get_by_label(PRICE);
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn a_typed_german_price_keeps_its_decimal_separator_across_a_language_change() -> Result<()> {
    let mut harness = open_with(with_fields)?;
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let de = |key| {
        crate::translation::german(
            include_str!("../../../languages/de-DE/home.ftl"),
            key,
            &[("commodity", "42")],
        )
        .ok_or("missing translation")
    };
    activate(&mut harness, &de("home-ocr_edit_price")?);
    let label = format!("{} (aUEC/SCU)", de("home-ocr_new_price")?);
    let price = harness.get_by_role_and_label(Role::TextInput, &label);
    assert_eq!(price.accesskit_node().value().as_deref(), Some("2700,5"));
    price.set_text_value_accesskit("42,75");
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::English));
    harness.run();
    assert_eq!(
        harness
            .get_by_label(PRICE_INPUT)
            .accesskit_node()
            .value()
            .as_deref(),
        Some("42,75")
    );
    activate(&mut harness, SAVE);
    let command = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("save")?;
    assert!(
        matches!(command.decision(), OcrDecision::CorrectPrice(CommodityId(42), Some(value))
        if value.to_string() == "42.75")
    );
    Ok(())
}

#[test]
fn undo_cannot_transfer_an_abandoned_price_to_stock_or_another_edit() -> Result<()> {
    let mut harness = open_with(with_fields)?;
    activate(&mut harness, EDIT);
    harness
        .get_by_label(PRICE_INPUT)
        .set_text_value_accesskit("42");
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    for (trigger, input, expected) in [
        (
            "Edit stock for commodity 42",
            "Stock for commodity 42 (SCU)",
            "0",
        ),
        (EDIT, PRICE_INPUT, "2700.5"),
    ] {
        activate(&mut harness, trigger);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
        harness.run();
        assert_eq!(
            harness
                .get_by_label(input)
                .accesskit_node()
                .value()
                .as_deref(),
            Some(expected)
        );
        harness.key_press(Key::Escape);
        harness.run();
    }
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn enter_in_the_amount_field_moves_to_save_without_committing_the_edit() -> Result<()> {
    let mut harness = open_with(with_fields)?;
    activate(&mut harness, EDIT);
    harness
        .get_by_label(PRICE_INPUT)
        .set_text_value_accesskit("42");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(harness.get_by_label(SAVE).is_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.get_by_label(EDIT).is_focused());
    harness.get_by_label(PRICE);
    Ok(())
}

#[test]
fn expiry_moves_focus_from_the_disabled_input_to_cancel_then_back_to_the_value() -> Result<()> {
    let mut harness = open_with(with_fields)?;
    activate(&mut harness, "Confirm observation age");
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("time")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: request.ticket,
        checked: Timestamp::from_seconds(4_615),
        result: Err(OcrDraftError::Invalid),
    });
    harness.run();
    activate(&mut harness, EDIT);
    assert!(harness.get_by_label(PRICE_INPUT).is_focused());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrAgeChecked {
            ticket: request.ticket,
            checked: Timestamp::from_seconds(90_000),
        });
    harness.run();
    assert!(harness.get_by_label("Cancel edit").is_focused());
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    assert!(!harness.get_by_label(SAVE).accesskit_node().is_busy());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label(EDIT).is_none());
    assert!(harness.get_by_label(PRICE).is_focused());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}
