// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A local worksheet for one selected queue image.

use super::super::super::names::{self, FIRST, UNDECIDED};
use super::super::pair_with;
use super::{HEADING, PIN, PREVIEW, activate, pair, read};
use crate::Fixture;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, ReportId, Timestamp};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, OcrSaveOutcome};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const OPEN: &str = "Preview this image’s readings";
const HIDE: &str = "Hide this image’s readings";
const SAVE: &str = "Save local draft";

fn single() -> Result<Harness<'static, Fixture>, String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    Ok(harness)
}

fn preview(harness: &mut Harness<'_, Fixture>) -> Result<BackgroundEvent, String> {
    activate(harness, OPEN);
    let request = harness
        .state_mut()
        .shell
        .take_shop_group_check()
        .ok_or("single request")?;
    harness.run();
    assert!(harness.get_by_label(OPEN).is_focused());
    for name in [
        OPEN,
        "Check location locally",
        "Read shop locally",
        "Preview both areas",
    ] {
        assert!(
            harness.get_by_label(name).accesskit_node().is_disabled(),
            "{name}"
        );
    }
    assert!(harness.state_mut().shell.take_shop_group_check().is_none());
    Ok(request.assess(Timestamp::from_seconds(120)))
}

#[test]
fn one_image_keeps_its_choices_and_saves_only_after_explicit_review() -> Result<(), String> {
    let mut harness = single()?;
    assert!(harness.query_by_label(PREVIEW).is_none());
    let reply = preview(&mut harness)?;
    harness.state_mut().shell.receive(reply);
    harness.run();
    assert!(harness.get_by_label(HIDE).is_focused());
    harness.get_by_label(HEADING);
    harness.get_by_label("Page 1 · Image 1");
    assert!(harness.query_by_label_contains("Page 2 ·").is_none());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    let choice = "Choose · Image 1 · Agricium (42) · Stock · 0 SCU";
    harness.get_by_label(choice).focus();
    harness.run();
    let button = harness.get_by_label(choice);
    crate::control_paint::assert_focused_visible(&harness, &button, choice)?;
    let detail = harness.get_by_label("Field detail").rect();
    assert!(button.rect().bottom() <= detail.top() && detail.bottom() <= 320.);
    harness.key_press(egui::Key::Space);
    harness.run();
    activate(&mut harness, HIDE);
    assert!(harness.query_by_label(SAVE).is_none());
    activate(&mut harness, OPEN);
    harness.get_by_label("Clear selection · Image 1 · Agricium (42) · Stock · 0 SCU");
    assert!(harness.state_mut().shell.take_shop_group_check().is_none());
    activate(&mut harness, SAVE);
    let shell = &mut harness.state_mut().shell;
    let save = shell.take_ocr_save().ok_or("single save")?;
    assert!(shell.take_ocr_save().is_none());
    let draft = save.draft();
    assert_eq!(draft.pages().len(), 1);
    assert_eq!(
        draft.pages()[0].source().capture(),
        crate::captures::capture_id(1)
    );
    assert!(draft.price(CommodityId(42)).is_none());
    let stock = draft
        .stock(CommodityId(42))
        .ok_or("missing selected zero")?;
    assert_eq!(stock.value(), "0".parse().unwrap());
    assert_eq!(
        stock.source().ok_or("missing stock source")?.capture(),
        crate::captures::capture_id(1)
    );
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: save.ticket(),
        result: Ok(OcrSaveOutcome::Created(ReportId(11))),
    });
    harness.run();
    harness.get_by_label("Draft saved locally.");
    harness.get_by_label("Image 1 of 1");
    assert!(harness.query_by_label(HEADING).is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn a_new_terminal_decision_rejects_the_stale_single_image_reply() -> Result<(), String> {
    let mut harness = single()?;
    let stale = preview(&mut harness)?;
    activate(&mut harness, "Clear terminal choice");
    assert!(harness.query_by_label(OPEN).is_none());
    activate(&mut harness, "Orbituary · UEX ID 3");
    let current = preview(&mut harness)?;
    harness.state_mut().shell.receive(stale);
    harness.run();
    assert!(harness.query_by_label(SAVE).is_none());
    harness.state_mut().shell.receive(current);
    harness.run();
    harness.get_by_label(SAVE);
    activate(&mut harness, PIN);
    assert!(harness.query_by_label(SAVE).is_none());
    assert!(harness.query_by_label(PREVIEW).is_none());
    Ok(())
}

#[test]
fn a_single_review_survives_language_switching_and_keeps_keyboard_focus() -> Result<(), String> {
    let mut harness = single()?;
    let reply = preview(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, false)
            .with_ui_language(UiLanguage::German),
    ));
    shell.receive(reply);
    harness.run();
    let de = Catalogue::german().map_err(|error| error.to_string())?;
    let hide = de.text("queue.single_hide");
    let button = harness.get_by_label(hide);
    crate::control_paint::assert_focused_visible(&harness, &button, hide)?;
    harness.get_by_label(de.text("queue.save_draft"));
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(
        harness
            .get_by_label(de.text("queue.single_preview"))
            .is_focused()
    );
    assert!(
        harness
            .query_by_label(de.text("queue.save_draft"))
            .is_none()
    );
    Ok(())
}

#[test]
fn an_unclear_name_needs_a_decision_before_a_single_preview() -> Result<(), String> {
    let mut harness = pair_with(egui::vec2(800., 640.), names::catalogue())?;
    read(&mut harness, "¤9,200/SCU")?;
    let refusal = preview(&mut harness)?;
    harness.state_mut().shell.receive(refusal);
    harness.run();
    harness.get_by_label_contains("Cannot prepare this image for review.");
    assert!(harness.query_by_label(SAVE).is_none());
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, FIRST);
    let result = preview(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(SAVE);
    harness
        .get_by_label("Commodity · Agricium · UEX ID 42")
        .focus();
    harness.run();
    activate(&mut harness, "Clear choice");
    assert!(harness.query_by_label(SAVE).is_none());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    Ok(())
}

#[test]
fn a_new_single_preview_cannot_inherit_a_comparison_or_a_late_save() -> Result<(), String> {
    let mut harness = super::comparison()?;
    let result = super::request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    activate(&mut harness, "Clear comparison");
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    let result = preview(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label("Page 1 · Image 2");
    assert!(harness.query_by_label("Page 1 · Image 1").is_none());
    activate(&mut harness, SAVE);
    let save = harness
        .state_mut()
        .shell
        .take_ocr_save()
        .ok_or("missing save")?;
    assert_eq!(save.draft().pages().len(), 1);
    assert_eq!(
        save.draft().pages()[0].source().capture(),
        crate::captures::capture_id(2)
    );
    Ok(())
}
