// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit keyboard split of a saved draft in the local workspace.

use super::super::recovery::activate;
use super::{manual, page, saved, settings};
use crate::Fixture;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{OcrDraftError, Theme, UiLanguage};

const OPEN: &str = "Split OCR draft";
const CONFIRM: &str = "Save as two drafts";
const CANCEL: &str = "Cancel split";

fn open(pages: usize) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 2.)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::English));
    shell.leave_settings();
    shell.receive(manual());
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(vec![ReportId(1)])));
    harness.run();
    activate(&mut harness, "Inspect OCR draft 1");
    let shell = &mut harness.state_mut().shell;
    let (ticket, id) = shell.take_ocr_request().ok_or("open")?;
    let mut draft = saved(id)?;
    draft.pages = vec![page(3)?, page(1)?, page(2)?];
    draft.pages.truncate(pages);
    shell.receive(BackgroundEvent::OcrOpened {
        ticket,
        checked: Timestamp::from_seconds(120),
        result: Ok(draft),
    });
    harness.run();
    activate(&mut harness, OPEN);
    Ok(harness)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__keyboard_split_shows_the_boundary_then_requires_a_separate_save() -> Result<(), String>
{
    let mut harness = open(3)?;
    let more = "Keep one more capture";
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(more), more)?;
    harness.get_by_label("Keep 1 of 3 captures in this draft.");
    harness.get_by_label("Last page kept · Source page 2");
    harness.get_by_label("First page moved · Source page 3");
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label("Keep 2 of 3 captures in this draft.");
    harness.get_by_label("First page moved · Source page 1");
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let de = Catalogue::german().map_err(|error| error.to_string())?;
    let back = de.text("home.ocr_split_less");
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    harness.key_press(Key::Space);
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::English));
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_split().is_none());
    activate(&mut harness, CANCEL);
    assert!(harness.state_mut().shell.take_ocr_split().is_none());
    assert!(harness.query_by_label(CONFIRM).is_none());
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(OPEN), OPEN)?;
    activate(&mut harness, OPEN);
    activate(&mut harness, "Keep one more capture");
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let action = shell.take_ocr_split().ok_or("split")?;
    assert_eq!(action.keep, 2);
    assert_eq!(action.shown.id, ReportId(1));
    assert!(shell.take_ocr_split().is_none());
    assert!(shell.take_ocr_decision().is_none());
    assert!(shell.take_submission_command().is_none());
    harness.run();
    assert!(
        harness
            .get_by_label(CANCEL)
            .accesskit_node()
            .data()
            .is_disabled()
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSplit {
            ticket: action.ticket,
            result: Ok(ReportId(2)),
        });
    harness.run();
    harness.get_by_label("Created OCR draft 2. Review both drafts separately.");
    harness.get_by_label("Inspect OCR draft 1");
    harness.get_by_label("Inspect OCR draft 2");
    assert!(harness.query_by_label(CONFIRM).is_none());
    assert!(harness.state_mut().shell.take_ocr_split().is_none());
    Ok(())
}

#[test]
fn failed_split_preserves_selection_and_does_not_retry_itself() -> Result<(), String> {
    let mut harness = open(3)?;
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let action = shell.take_ocr_split().ok_or("split")?;
    shell.receive(BackgroundEvent::OcrSplit {
        ticket: action.ticket,
        result: Err(OcrDraftError::Unavailable),
    });
    harness.run();
    harness.get_by_label("Could not split the draft. Check the saved images and try again.");
    assert!(harness.state_mut().shell.take_ocr_split().is_none());
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let retry = shell.take_ocr_split().ok_or("retry")?;
    shell.receive(BackgroundEvent::OcrSplit {
        ticket: action.ticket,
        result: Ok(ReportId(2)),
    });
    shell.receive(BackgroundEvent::OcrSplit {
        ticket: retry.ticket,
        result: Err(OcrDraftError::Conflict),
    });
    harness.run();
    assert!(harness.query_by_label("Inspect OCR draft 2").is_none());
    harness.get_by_label("The draft changed or expired. Reopen it before splitting.");
    activate(&mut harness, CANCEL);
    harness.get_by_label(OPEN);
    Ok(())
}

#[test]
fn the_only_boundary_opens_on_cancel_and_leaves_save_explicit() -> Result<(), String> {
    let mut harness = open(2)?;
    harness.get_by_label("Keep 1 of 2 captures in this draft.");
    harness.get_by_label("Last page kept · Source page 2");
    harness.get_by_label("First page moved · Source page 1");
    assert!(harness.query_by_label("Keep one more capture").is_none());
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(CANCEL), CANCEL)?;
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_split().is_none());
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(OPEN), OPEN)?;
    Ok(())
}
