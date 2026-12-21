// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selecting and omitting a complete size strip on a verified original.

use super::super::{page, saved};
use super::{OPEN, SIZES, activate, open_with, originals, reply, request, settings};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError, UiLanguage};

const USE: &str = "Use these container sizes for commodity 42";
const OMIT: &str = "Omit container sizes for commodity 42";
const EMPTY: &str = "Container sizes for commodity 42 · Not sent – no sizes adopted";

#[test]
fn only_the_verified_card_offers_its_own_sizes() -> Result<(), String> {
    let mut harness = open_with(originals)?;
    activate(&mut harness, OPEN);
    harness.get_by_label(EMPTY);
    assert!(harness.query_by_label(USE).is_none());
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    harness.get_by_label(USE).focus();
    harness.run();
    let action = harness.get_by_label(USE);
    crate::control_paint::assert_focused_visible(&harness, &action, USE)?;
    assert!(
        action
            .accesskit_node()
            .data()
            .description()
            .is_some_and(|text| text.contains(SIZES))
    );
    activate(&mut harness, USE);
    let shell = &mut harness.state_mut().shell;
    let command = shell.take_ocr_decision().ok_or("size choice")?;
    let id = CommodityId(42);
    assert!(
        matches!(command.decision(), OcrDecision::ChooseSizes(row, Some(source))
        if row == id && source == command.shown.choices[&id].sources[0])
    );
    let mut updated = saved(command.shown.id)?;
    updated.pages.push(page(2)?);
    originals(&mut updated)?;
    let checked = Timestamp::from_seconds(4_612);
    updated
        .decide(&command.shown, command.decision(), checked, || {
            Err(OcrDraftError::Invalid)
        })
        .map_err(|error| format!("{error:?}"))?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: command.ticket,
        checked,
        result: Ok(updated),
    });
    harness.run();
    let selected = "Container sizes for commodity 42 · 8, 16, 24, 32 SCU · Page 1 · Card 3";
    harness.get_by_label(selected);
    assert!(harness.query_by_label(EMPTY).is_none());
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(OMIT), OMIT)?;
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let omit = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_omit_sizes",
        &[("commodity", "42")],
    )
    .ok_or("translated size action")?;
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(&omit), &omit)?;
    activate(&mut harness, &omit);
    let clear = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("omit sizes")?;
    assert!(matches!(clear.decision(), OcrDecision::ChooseSizes(row, None) if row == id));
    Ok(())
}
