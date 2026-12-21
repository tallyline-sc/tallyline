// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit save requests from a preview, with one ticket for each decision.

#[path = "save_focus.rs"]
mod focus;
#[path = "save_inventory.rs"]
mod inventory;
#[path = "save_join.rs"]
mod join;
#[path = "save_space.rs"]
mod space;

use super::{HEADING, activate, comparison, request};
use egui_kittest::kittest::Queryable;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_ui::api::model::{BackgroundEvent, OcrSaveOutcome};

const SAVE: &str = "Save local draft";
const SEPARATE: &str = "Create a separate draft";

#[test]
fn separate_creation_requires_a_new_click_and_the_current_ticket() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(HEADING);
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    assert_eq!(save.draft().pages().len(), 2);
    assert!(save.separate_from().is_none());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Ok(OcrSaveOutcome::Choose(vec![ReportId(3), ReportId(9)])),
        });
    harness.run();
    harness.get_by_label(SEPARATE);
    for id in [3, 9] {
        harness.get_by_label(&format!("Open draft · Report {id}"));
    }
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    activate(&mut harness, SEPARATE);
    let next = harness
        .state_mut()
        .shell
        .take_ocr_save()
        .ok_or("separate")?;
    assert_ne!(save.ticket(), next.ticket());
    assert_eq!(next.separate_from(), Some(save.ticket()));
    for ticket in [save.ticket(), next.ticket()] {
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::OcrSaved {
                ticket,
                result: Ok(OcrSaveOutcome::Created(ReportId(12))),
            });
        harness.run();
        assert_eq!(
            harness.query_by_label(HEADING).is_some(),
            ticket == save.ticket()
        );
    }
    harness.get_by_label("Draft saved locally.");
    assert!(harness.query_by_label("Next image").is_none());
    assert!(harness.query_by_label("Previous image").is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_last_saved_images_return_navigation_focus_to_the_queue_menu() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    let button = harness.get_by_role_and_label(egui::Role::Button, "Previous image");
    button.focus();
    harness.run();
    assert!(harness.get_by_label("Previous image").is_focused());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Ok(OcrSaveOutcome::Created(ReportId(12))),
        });
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(egui::Role::Button, "Queue and history")
            .is_focused()
    );
    Ok(())
}

#[test]
fn delayed_save_keeps_the_selected_arrival_and_renumbers_the_pending_channel() -> Result<(), String>
{
    use crate::captures;
    use tallyline_capture::api::model::FolderEvidence;
    use tallyline_ui::api::model::{GameWitnessView, LocalCommand};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let shell = &mut harness.state_mut().shell;
    let save = shell.take_ocr_save().ok_or("save")?;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(captures::admission(3, FolderEvidence::default()));
    shell.receive(captures::admission(4, FolderEvidence::default()));
    harness.run();
    activate(&mut harness, "Next image");
    activate(&mut harness, "Next image");
    activate(&mut harness, "Use LIVE for image 4 · UEX LIVE");
    let Some(LocalCommand::AssignCapture { ticket, .. }) =
        harness.state_mut().shell.take_capture_assignment()
    else {
        return Err("missing channel choice for image 4".to_owned());
    };
    activate(&mut harness, "Previous image");
    harness.get_by_label("Image 3 of 4");
    harness.get_by_label("Saving the game channel for image 4.");

    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Ok(OcrSaveOutcome::Created(ReportId(12))),
        });
    harness.run();
    harness.get_by_label("Image 1 of 2");
    assert!(harness.get_by_label("Next image").is_focused());
    harness.get_by_label("Saving the game channel for image 2.");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Err(tallyline_ui::api::model::CaptureChoiceError::Unconfirmed),
        });
    harness.run();
    harness.get_by_label("Use LIVE for image 1 · UEX LIVE");
    harness.get_by_label(
        "Could not confirm the saved channel for image 2. Restart Tallyline to check it.",
    );
    Ok(())
}

#[test]
fn cancelling_a_match_keeps_the_worksheet_and_drops_the_old_decision() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Ok(OcrSaveOutcome::Choose(vec![ReportId(9)])),
        });
    harness.run();
    activate(&mut harness, "Cancel");
    harness.get_by_label(HEADING);
    assert!(harness.query_by_label(SEPARATE).is_none());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    activate(&mut harness, SAVE);
    let again = harness
        .state_mut()
        .shell
        .take_ocr_save()
        .ok_or("new save")?;
    assert_ne!(again.ticket(), save.ticket());
    assert!(again.separate_from().is_none());
    Ok(())
}

fn offline() -> Result<BackgroundEvent, String> {
    use tallyline_reference_data::api::model::Endpoint;

    super::super::catalogue_event(
        super::super::super::commodity_list(),
        Some(Endpoint::Commodities),
    )
}

#[test]
fn offline_status_preserves_the_chosen_price_until_explicit_save() -> Result<(), String> {
    use tallyline_reference_data::api::model::ReferenceState;
    use tallyline_shared_kernel::api::model::CommodityId;

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(
        &mut harness,
        "Choose · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU",
    );
    for _ in 0..2 {
        harness.state_mut().shell.receive(offline()?);
        harness.run();
        let shell = &mut harness.state_mut().shell;
        assert_eq!(
            shell.reference_snapshot().ok_or("catalogue")?.state(),
            ReferenceState::Offline
        );
        assert!(shell.take_ocr_save().is_none());
        harness.get_by_label("Clear selection · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU");
    }
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    let price = save.draft().price(CommodityId(42)).ok_or("price")?;
    assert_eq!(price.value(), "9200".parse().unwrap());
    Ok(())
}

#[test]
fn offline_status_between_images_keeps_the_first_shop_comparable() -> Result<(), String> {
    use super::{PIN, pair, read};

    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    harness.state_mut().shell.receive(offline()?);
    harness.run();
    read(&mut harness, "¤9,300/SCU")?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(HEADING);
    Ok(())
}

#[test]
fn a_changed_offline_catalogue_expires_the_open_comparison() -> Result<(), String> {
    use tallyline_reference_data::api::model::{Endpoint, EndpointData};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.state_mut().shell.receive(offline()?);
    harness.run();
    harness.get_by_label(HEADING);
    let changed = super::super::catalogue_event(
        EndpointData::Commodities(Vec::new()),
        Some(Endpoint::GameVersions),
    )?;
    harness.state_mut().shell.receive(changed);
    harness.run();
    for label in [HEADING, super::super::CLEAR, SAVE] {
        assert!(harness.query_by_label(label).is_none());
    }
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    Ok(())
}

#[test]
fn saving_while_inspecting_the_last_visible_draft_keeps_it_accessible() -> Result<(), String> {
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(result);
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok((1..=6)
        .rev()
        .map(ReportId)
        .collect())));
    harness.run();
    activate(&mut harness, SAVE);
    let shell = &mut harness.state_mut().shell;
    let save = shell.take_ocr_save().ok_or("save")?;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, true)
            .with_ui_language(UiLanguage::English),
    ));
    shell.leave_settings();
    harness.run();
    activate(&mut harness, "Inspect OCR draft 2");
    let shell = &mut harness.state_mut().shell;
    let (ticket, id) = shell.take_ocr_request().ok_or("inspect")?;
    assert_eq!(id, ReportId(2));
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: save.ticket(),
        result: Ok(OcrSaveOutcome::Created(ReportId(7))),
    });
    harness.run();
    harness.get_by_label("Close OCR draft 2");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrOpened {
            checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_612),
            ticket,
            result: Ok(crate::captures::ocr::saved(id)?),
        });
    harness.run();
    harness.get_by_label("Draft 2 · LIVE · Buy · UEX ID 11");
    activate(&mut harness, "Close OCR draft 2");
    activate(&mut harness, "Previous OCR drafts");
    harness.get_by_label("Inspect OCR draft 7");
    assert!(harness.state_mut().shell.take_ocr_request().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
