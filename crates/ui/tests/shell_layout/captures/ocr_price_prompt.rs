// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact price decisions require the same focused control and the requested image.

use super::super::reply;
use super::{NOW, PRICE, Result, STOCK, activate, check, references, reviewing};
use crate::Fixture;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_ui::api::model::{BackgroundEvent, InspectionTicket};

fn major_dialog() -> Result<Harness<'static, Fixture>> {
    let mut harness = reviewing()?;
    show_dialog(&mut harness)?;
    Ok(harness)
}

fn show_dialog(harness: &mut Harness<'_, Fixture>) -> Result<()> {
    let source = start_dialog(harness)?;
    harness.state_mut().shell.receive(reply(source)?);
    harness.run();
    Ok(())
}

fn start_dialog(
    harness: &mut Harness<'_, Fixture>,
) -> Result<tallyline_ui::api::model::OcrPanelRequest> {
    let result = check(harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let trigger = "Confirm price for commodity 42";
    activate(harness, trigger);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_decision().is_none());
    Ok(shell.take_ocr_panel_request().ok_or("masked source")?)
}

#[test]
fn the_major_price_requires_its_source_and_a_separate_explicit_confirmation() -> Result<()> {
    let mut harness = major_dialog()?;
    let trigger = "Confirm price for commodity 42";
    let title = "Confirm this exact value";
    harness.get_by_label(title);
    assert!(harness.get_by_label("Cancel").is_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label(title).is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(harness.get_by_label(trigger).is_focused());
    activate(&mut harness, trigger);
    activate(&mut harness, "Approve this exact value");
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("decision")?;
    assert!(matches!(
        request.decision(),
        tallyline_workflows::api::model::OcrDecision::ConfirmPrice { shown, .. }
            if shown.row() == CommodityId(42)
    ));
    assert!(shell.take_ocr_decision().is_none());
    harness.run();
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(PRICE), PRICE)?;
    Ok(())
}

#[test]
fn a_new_reference_closes_an_open_price_dialog_without_confirming() -> Result<()> {
    let mut harness = major_dialog()?;
    harness.get_by_label("Confirm this exact value");
    harness.state_mut().shell.receive(references("1100")?);
    harness.run();
    assert!(harness.query_by_label("Approve this exact value").is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(PRICE), PRICE)?;
    let latest = check(&mut harness)?;
    harness.state_mut().shell.receive(latest);
    harness.run();
    assert!(harness.query_by_label("Approve this exact value").is_none());
    harness.get_by_label("Confirm price for commodity 42");
    Ok(())
}

#[test]
fn a_price_conflict_rechecks_the_reference_and_reports_the_affected_commodity() -> Result<()> {
    let mut harness = major_dialog()?;
    activate(&mut harness, "Approve this exact value");
    let request = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("decision")?;
    harness.run();
    activate(&mut harness, "Next commodity");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: NOW,
            result: Err(tallyline_workflows::api::model::OcrDraftError::Conflict),
        });
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let failure = harness.get_by_label(
        "Could not save the price confirmation for commodity 42. Check the latest comparison.",
    );
    assert_eq!(
        failure.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn an_immediate_conflict_restores_price_focus_only_once() -> Result<()> {
    let mut harness = major_dialog()?;
    harness.get_by_label("Approve this exact value").focus();
    harness.run();
    harness.key_down(Key::Space);
    harness.step();
    harness.key_up(Key::Space);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("decision")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: request.ticket,
        checked: NOW,
        result: Err(tallyline_workflows::api::model::OcrDraftError::Conflict),
    });
    harness.run();
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(PRICE), PRICE)?;
    harness.get_by_label(STOCK).focus();
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(STOCK), STOCK)?;
    Ok(())
}

#[test]
fn leaving_the_price_prompt_cancels_the_intent_while_the_page_loads() -> Result<()> {
    for key in [Key::Tab, Key::Escape] {
        let mut harness = reviewing()?;
        let trigger = "Confirm price for commodity 42";
        let source = start_dialog(&mut harness)?;
        harness.key_press(key);
        harness.run();
        let focus = if key == Key::Tab { STOCK } else { trigger };
        assert!(
            harness.get_by_label(focus).is_focused(),
            "{key:?} · {focus}"
        );
        harness.state_mut().shell.receive(reply(source)?);
        harness.run();
        assert!(harness.query_by_label("Confirm this exact value").is_none());
        assert!(
            harness.get_by_label(focus).is_focused(),
            "{key:?} · {focus}"
        );
        assert!(harness.state_mut().shell.take_ocr_decision().is_none());
        activate(&mut harness, trigger);
        harness.get_by_label("Confirm this exact value");
    }
    Ok(())
}

fn expiring() -> Result<(Harness<'static, Fixture>, InspectionTicket)> {
    let mut harness = reviewing()?;
    activate(&mut harness, "Confirm observation age");
    let shell = &mut harness.state_mut().shell;
    let ticket = shell.take_ocr_decision().ok_or("time")?.ticket;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket,
        checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_615),
        result: Err(tallyline_workflows::api::model::OcrDraftError::Invalid),
    });
    harness.run();
    Ok((harness, ticket))
}

fn expire(harness: &mut Harness<'_, Fixture>, ticket: InspectionTicket) {
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrAgeChecked {
            ticket,
            checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(90_000),
        });
    harness.run();
    harness.get_by_label("The observation is too old to release.");
    assert!(harness.query_by_label("Confirm this exact value").is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
}

#[test]
fn expiry_closes_the_price_dialog_and_restores_the_field() -> Result<()> {
    let (mut harness, ticket) = expiring()?;
    show_dialog(&mut harness)?;
    assert!(harness.get_by_label("Cancel").is_focused());
    expire(&mut harness, ticket);
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(PRICE), PRICE)?;
    Ok(())
}

#[test]
fn expiry_while_loading_respects_focus_moved_away_from_the_trigger() -> Result<()> {
    for moved in [false, true] {
        let (mut harness, ticket) = expiring()?;
        let source = start_dialog(&mut harness)?;
        if moved {
            harness.key_press(Key::Tab);
            harness.run();
        }
        expire(&mut harness, ticket);
        let target = if moved { STOCK } else { PRICE };
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_label(target),
            target,
        )?;
        harness.state_mut().shell.receive(reply(source)?);
        harness.run();
        assert!(harness.query_by_label("Confirm this exact value").is_none());
        assert!(harness.get_by_label(target).is_focused());
    }
    Ok(())
}
