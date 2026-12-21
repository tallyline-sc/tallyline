// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard status selection and independent comparison on a saved OCR draft.

use super::{Result, activate, check, open_with};
use crate::Fixture;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::num::NonZeroU8;
use tallyline_reference_data::api::model::{
    EndpointData, PricePrior, PriorProvenance, PriorValues, StatusLevel, StatusLevels,
    TerminalPriors,
};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, OcrDraftError};

fn level(code: u8, name: &str) -> Result<StatusLevel> {
    Ok(StatusLevel {
        code: NonZeroU8::new(code).ok_or("positive code")?,
        name: name.to_owned(),
        short_name: name.to_owned(),
        abbreviation: code.to_string(),
    })
}

fn prior_data() -> Result<EndpointData> {
    let prior = PricePrior::new(
        CommodityId(42),
        TradeSide::Buy,
        PriorValues {
            price: "2200".parse()?,
            stock: "54".parse()?,
            status: NonZeroU8::new(4),
            container_sizes: Vec::new(),
        },
        PriorProvenance {
            game_version: "4.10.2".to_owned(),
            modified_at: Timestamp::from_seconds(90),
        },
    )?;
    Ok(EndpointData::TerminalPriors(TerminalPriors::new(
        TerminalId(11),
        vec![prior],
    )?))
}

fn prepare(draft: &mut OcrDraft, code: Option<NonZeroU8>) -> std::result::Result<(), String> {
    let row = draft.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    row.price = None;
    row.stock = None;
    row.status = code;
    Ok(())
}

fn worksheet(code: Option<NonZeroU8>) -> Result<Harness<'static, Fixture>> {
    let mut harness = open_with(|draft| prepare(draft, code))?;
    let levels = StatusLevels {
        buy: vec![level(1, "Out of stock")?, level(4, "High inventory")?],
        sell: vec![level(7, "High demand")?],
    };
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(crate::age::cached_references(vec![
        EndpointData::StatusLevels(levels),
        prior_data()?,
    ])?);
    harness.run();
    Ok(harness)
}

#[test]
fn choose_only_from_the_displayed_side_without_prefilling() -> Result<()> {
    let mut harness = worksheet(None)?;
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, "Choose status for commodity 42");
    harness.get_by_label("Status · No value selected");
    assert!(harness.query_by_label("7 · High demand").is_none());
    activate(&mut harness, "1 · Out of stock");
    let request = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("status choice")?;
    assert!(
        matches!(request.decision(), OcrDecision::SetStatus {id: CommodityId(42), value, ..} if value.get() == 1)
    );
    let mut updated = super::super::saved(request.shown.id)?;
    updated.pages.push(super::super::page(2)?);
    prepare(&mut updated, None)?;
    updated
        .decide(&request.shown, request.decision(), super::NOW, || {
            Err(OcrDraftError::Invalid)
        })
        .map_err(|error| format!("{error:?}"))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: super::NOW,
            result: Ok(updated),
        });
    harness.run();
    harness.get_by_label("Status · 1 · Out of stock");
    let label = "Choose status for commodity 42";
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(label), label)?;
    Ok(())
}

#[test]
fn status_alone_supports_keyboard_comparison_and_exact_confirmation() -> Result<()> {
    let mut harness = worksheet(NonZeroU8::new(1))?;
    let reply = check(&mut harness)?;
    harness.state_mut().shell.receive(reply);
    harness.run();
    harness.key_press(Key::F8);
    harness.run();
    let label = "Status · 1 · Out of stock";
    let target = harness.get_by_label(label);
    crate::control_paint::assert_focused_visible(&harness, &target, label)?;
    let description = target
        .accesskit_node()
        .data()
        .description()
        .ok_or("status details")?;
    assert!(
        description.contains("UEX reference: 4") && description.contains("Major deviation"),
        "{description}"
    );
    activate(&mut harness, "Confirm status for commodity 42");
    harness.get_by_label("Status code: 1");
    assert!(harness.get_by_label("Cancel").is_focused());
    activate(&mut harness, "Approve this exact value");
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    let request = shell.take_ocr_decision().ok_or("approval")?;
    assert!(
        matches!(request.decision(), OcrDecision::ConfirmStatus {shown,..} if shown.row() == CommodityId(42) && shown.value().get() == 1)
    );
    Ok(())
}

#[test]
fn clearing_status_is_a_separate_action() -> Result<()> {
    let mut harness = worksheet(NonZeroU8::new(1))?;
    activate(&mut harness, "Choose status for commodity 42");
    activate(&mut harness, "Clear status for commodity 42");
    let request = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("clear")?;
    assert!(matches!(
        request.decision(),
        OcrDecision::ClearStatus(CommodityId(42))
    ));
    Ok(())
}

#[test]
fn replacing_the_catalogue_cancels_the_choice_and_stops_approval_of_unknown_codes() -> Result<()> {
    let mut harness = worksheet(None)?;
    activate(&mut harness, "Choose status for commodity 42");
    activate(&mut harness, "1 · Out of stock");
    let shell = &mut harness.state_mut().shell;
    shell.receive(super::references("1200")?);
    assert!(shell.take_ocr_decision().is_none());

    let mut harness = worksheet(NonZeroU8::new(1))?;
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_references(vec![prior_data()?])?);
    let response = check(&mut harness)?;
    harness.state_mut().shell.receive(response);
    harness.run();
    harness.get_by_label("Status · 1");
    assert!(
        harness
            .query_by_label("Confirm status for commodity 42")
            .is_none()
    );
    activate(&mut harness, "Choose status for commodity 42");
    harness.get_by_label("Clear status for commodity 42");
    Ok(())
}

#[test]
fn german_status_conflict_is_announced_for_the_correct_commodity() -> Result<()> {
    use super::super::{UiLanguage, settings};
    let mut harness = worksheet(NonZeroU8::new(1))?;
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let de = |key| {
        crate::translation::german(
            include_str!("../../../languages/de-DE/review.ftl"),
            key,
            &[("commodity", "42")],
        )
        .ok_or("missing translation")
    };
    activate(
        &mut harness,
        &format!("{} 42", de("review-confirm_status")?),
    );
    assert!(harness.get_by_label(&de("review-cancel")?).is_focused());
    activate(&mut harness, &de("review-approve")?);
    let request = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("approval")?;
    harness.run();
    harness.get_by_label(&de("review-saving_status")?);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: super::NOW,
            result: Err(OcrDraftError::Conflict),
        });
    harness.run();
    let message = de("review-status_save_failed")?;
    let failure = harness.get_by_label(&message);
    assert_eq!(
        failure.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    Ok(())
}
