// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selecting a saved card updates only the chosen working field.

use super::super::{page, reply, request, saved};
use super::{NOW, PRICE, Result, activate, check, open_with, references, with_fields};
use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, OcrDraftError};

const CHOOSE: &str = "Use this price for commodity 42";
const CHOSEN: &str = "Current price source for commodity 42";

fn typed(draft: &mut OcrDraft) -> std::result::Result<(), String> {
    with_fields(draft)?;
    let row = draft.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    let price = row.price.as_mut().ok_or("working price")?;
    price.source = None;
    price.value = "1000".parse().map_err(|error| format!("{error:?}"))?;
    row.stock = None;
    Ok(())
}

#[test]
fn a_new_price_source_supersedes_a_late_comparison_and_keeps_keyboard_focus() -> Result<()> {
    let mut harness = open_with(typed)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(references("1000")?);
    harness.run();
    activate(&mut harness, "Show original cards");
    assert!(harness.query_by_label(CHOOSE).is_none());
    let source = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    let stale = check(&mut harness)?;
    activate(&mut harness, CHOOSE);
    let shell = &mut harness.state_mut().shell;
    let action = shell.take_ocr_decision().ok_or("price choice")?;
    assert!(shell.take_ocr_decision().is_none());
    let id = CommodityId(42);
    let original = action.shown.choices[&id].sources[0];
    assert!(
        matches!(action.decision(), OcrDecision::ChoosePrice(row, card) if row == id && card == original)
    );
    let mut updated = saved(action.shown.id)?;
    updated.pages.push(page(2)?);
    typed(&mut updated)?;
    updated
        .decide(&action.shown, action.decision(), NOW, || {
            Err(OcrDraftError::Invalid)
        })
        .map_err(|e| format!("{e:?}"))?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: action.ticket,
        checked: NOW,
        result: Ok(updated),
    });
    shell.receive(stale);
    harness.run();
    harness.get_by_label(PRICE);
    harness.get_by_label("Stock · No value selected");
    assert!(harness.get_by_label(CHOSEN).is_focused());
    let fresh = check(&mut harness)?;
    harness.state_mut().shell.receive(fresh);
    harness.run();
    harness.get_by_label("Confirm price for commodity 42");
    assert!(harness.get_by_label(CHOSEN).is_focused());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn a_stock_choice_needs_visible_evidence_and_never_replaces_the_price_on_failure() -> Result<()> {
    let mut harness = open_with(typed)?;
    activate(&mut harness, "Show original cards");
    let source = request(&mut harness, "Show masked page 1")?;
    let available = crate::texture_support::withheld(&harness.ctx);
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    harness.get_by_label("Both areas must be visible. The preview is unavailable on this device.");
    let stock = "Use this stock for commodity 42";
    assert!(harness.query_by_label(stock).is_none());
    assert!(harness.query_by_label(CHOOSE).is_none());
    available.store(true, std::sync::atomic::Ordering::Relaxed);
    harness.run();
    activate(&mut harness, stock);
    let command = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("stock choice")?;
    let id = CommodityId(42);
    assert!(
        matches!(command.decision(), OcrDecision::ChooseStock(row, source)
        if row == id && source == command.shown.choices[&id].sources[0])
    );
    harness.run();
    harness.key_press(egui::Key::Enter);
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
    harness.get_by_label(
        "Could not verify the saved choice for commodity 42. Reopen the draft to check it.",
    );
    harness.get_by_label("Stock · No value selected");
    harness.get_by_label("Price · 1,000 aUEC/SCU");
    assert!(harness.get_by_label(stock).is_focused());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn the_source_action_focuses_and_describes_the_matching_original_amount() -> Result<()> {
    let mut harness = open_with(typed)?;
    activate(&mut harness, "Show original cards");
    let source = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    harness.get_by_label("Quantity (SCU) · 0").focus();
    harness.run();
    harness.get_by_label(CHOOSE).focus();
    harness.run();
    let price = "Price (aUEC/SCU) · 2,700.5";
    assert_eq!(
        harness.get_by_label(price).accesskit_node().toggled(),
        Some(Toggled::True)
    );
    let action = harness.get_by_label(CHOOSE);
    assert!(action.is_focused());
    let detail = action
        .accesskit_node()
        .data()
        .description()
        .ok_or("source")?;
    assert!(
        detail.contains("Page 1 · Card 3") && detail.contains(price),
        "{detail}"
    );
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn expiring_during_a_source_save_keeps_the_error_and_a_keyboard_anchor() -> Result<()> {
    let mut harness = open_with(typed)?;
    activate(&mut harness, "Show original cards");
    let source = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    activate(&mut harness, CHOOSE);
    let shell = &mut harness.state_mut().shell;
    let command = shell.take_ocr_decision().ok_or("price choice")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: command.ticket,
        checked: Timestamp::from_seconds(90_000),
        result: Err(OcrDraftError::Invalid),
    });
    harness.run();
    harness.get_by_label(
        "Could not verify the saved choice for commodity 42. Reopen the draft to check it.",
    );
    assert!(harness.query_by_label(CHOOSE).is_none());
    assert!(harness.get_by_label("Hide original cards").is_focused());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn an_open_editor_disables_a_card_choice_without_reporting_a_save() -> Result<()> {
    let mut harness = open_with(typed)?;
    activate(&mut harness, "Show original cards");
    let source = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    activate(&mut harness, "Edit price for commodity 42");
    let action = harness.get_by_label(CHOOSE);
    assert!(action.accesskit_node().is_disabled());
    assert!(!action.accesskit_node().is_busy());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}
