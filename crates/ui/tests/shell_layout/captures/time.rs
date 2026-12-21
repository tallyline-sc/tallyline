// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture time choices through the accessible image queue.

use super::recovery::{activate, queue};
use super::{at_time, capture_id, versions};
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, FolderEvidence,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, CaptureChoiceError, LocalCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const CONFIRM: &str = "Confirm the suggested capture time";
const EDIT: &str = "Enter an earlier time";
const FIELD: &str = "Earlier capture time (UTC)";
const SAVE: &str = "Save earlier time";

#[test]
fn confirming_the_suggested_time_preserves_milliseconds_and_waits_for_the_save()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 2.)?;
    let suggested = Timestamp::from_millis(10_250);
    let time = CaptureTime::from_resolution(
        None,
        suggested,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(versions(20));
    shell.receive(at_time(
        1,
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        },
        time,
    ));
    harness.run();
    harness.get_by_label("1970-01-01 00:00:10.250 UTC");
    activate(&mut harness, CONFIRM);
    let saving = harness.get_by_label("Saving the capture time for image 1.");
    assert_eq!(saving.accesskit_node().live(), Live::Polite);
    harness.get_by_label("Time from file modification");
    assert!(harness.query_by_label(CONFIRM).is_none());
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime {
        ticket,
        expected,
        at,
        ..
    }) = shell.take_capture_assignment()
    else {
        return Err("missing capture time confirmation".to_owned());
    };
    assert_eq!(expected.origin().id, capture_id(1));
    assert_eq!(expected.origin().time, time);
    assert_eq!(at, suggested);
    assert!(shell.take_capture_assignment().is_none());
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Ok(()),
    });
    harness.run();
    harness.get_by_label("Time confirmed by you");
    harness.get_by_label("1970-01-01 00:00:10.250 UTC");
    assert!(harness.query_by_label(CONFIRM).is_none());
    assert!(
        harness
            .query_by_label_contains("Check the capture time")
            .is_none()
    );
    Ok(())
}

#[test]
fn only_a_valid_earlier_utc_second_can_replace_the_suggestion() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, EDIT);
    let field = harness.get_by_role_and_label(Role::TextInput, FIELD);
    assert!(field.is_focused());
    assert!(
        field
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    assert!(harness.query_by_label(CONFIRM).is_none());
    for invalid in [
        "1970-02-31 00:00:00",
        "1970-01-01 00:00:10",
        "1970-01-01 00:00:11",
    ] {
        harness
            .get_by_role_and_label(Role::TextInput, FIELD)
            .set_text_value_accesskit(invalid);
        harness.run();
        activate(&mut harness, SAVE);
        let field = harness.get_by_role_and_label(Role::TextInput, FIELD);
        assert!(field.is_focused());
        assert!(field.accesskit_node().data().error_message().is_some());
        assert!(
            harness
                .state_mut()
                .shell
                .take_capture_assignment()
                .is_none()
        );
    }
    harness
        .get_by_role_and_label(Role::TextInput, FIELD)
        .set_text_value_accesskit("1970-01-01 00:00:09");
    harness.run();
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    harness.key_press(Key::Enter);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime {
        ticket,
        expected,
        at,
        ..
    }) = shell.take_capture_assignment()
    else {
        return Err("missing earlier capture time".to_owned());
    };
    assert_eq!(expected.origin().id, capture_id(1));
    assert_eq!(at, Timestamp::from_seconds(9));
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Ok(()),
    });
    harness.run();
    harness.get_by_label("1970-01-01 00:00:09 UTC");
    harness.get_by_label("Time confirmed by you");
    assert!(harness.query_by_label(EDIT).is_none());
    Ok(())
}

#[test]
fn changing_images_or_cancelling_clears_the_german_utc_entry() -> Result<(), String> {
    let mut harness = queue()?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let catalogue = Catalogue::german().map_err(|error| error.to_string())?;
    let edit = catalogue.text("home.ocr_change_time");
    let field = catalogue.text("queue.capture_time_input");
    let confirm = catalogue.text("queue.capture_confirm_time");
    harness.get_by_label(confirm);
    activate(&mut harness, edit);
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .set_text_value_accesskit("01.01.1970 00:00:08");
    harness.run();
    activate(&mut harness, catalogue.text("queue.capture_next"));
    harness.get_by_label(confirm);
    assert!(harness.query_by_label(field).is_none());
    activate(&mut harness, edit);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, field);
    assert!(
        input
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    input.set_text_value_accesskit("01.01.1970 00:00:07");
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, edit)
            .is_focused()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    activate(&mut harness, edit);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, field);
    assert!(
        input
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    input.set_text_value_accesskit("01.01.1970 00:00:06");
    harness.run();
    activate(&mut harness, catalogue.text("home.ocr_apply_time"));
    let Some(LocalCommand::ConfirmCaptureTime { expected, at, .. }) =
        harness.state_mut().shell.take_capture_assignment()
    else {
        return Err("missing German time choice".to_owned());
    };
    assert_eq!(expected.origin().id, capture_id(2));
    assert_eq!(at, Timestamp::from_seconds(6));
    Ok(())
}

#[test]
fn a_future_time_allows_a_retry_and_a_late_success_cannot_confirm_it() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime { ticket: first, .. }) =
        shell.take_capture_assignment()
    else {
        return Err("missing initial time confirmation".to_owned());
    };
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket: first,
        outcome: Err(CaptureChoiceError::Future),
    });
    harness.run();
    harness
        .get_by_label("The observation time is in the future. Review the time and system clock.");
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime { ticket, .. }) = shell.take_capture_assignment()
    else {
        return Err("missing retry".to_owned());
    };
    assert_ne!(ticket, first);
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket: first,
        outcome: Ok(()),
    });
    harness.run();
    harness.get_by_label("Saving the capture time for image 1.");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Err(CaptureChoiceError::Unconfirmed),
        });
    harness.run();
    harness.get_by_label(
        "Could not confirm the saved time for image 1. Restart Tallyline to check it.",
    );
    assert!(harness.query_by_label(CONFIRM).is_none());
    assert!(harness.query_by_label(EDIT).is_none());
    assert!(harness.query_by_label("Time confirmed by you").is_none());
    Ok(())
}

#[test]
fn the_expiry_warning_only_applies_to_the_exact_time_returned_by_the_worker() -> Result<(), String>
{
    use tallyline_workflows::api::model::CaptureTimeCheck;

    let mut harness = queue()?;
    activate(&mut harness, EDIT);
    harness
        .get_by_role_and_label(Role::TextInput, FIELD)
        .set_text_value_accesskit("1970-01-01 00:00:09");
    harness.run();
    activate(&mut harness, SAVE);
    let at = Timestamp::from_seconds(9);
    let keep = "Keep this time for local review only";
    for action in ["Review the capture time", keep] {
        let shell = &mut harness.state_mut().shell;
        let Some(LocalCommand::ConfirmCaptureTime { ticket, check, .. }) =
            shell.take_capture_assignment()
        else {
            return Err("missing initial time check".into());
        };
        assert_eq!(check, CaptureTimeCheck::Current);
        shell.receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Err(CaptureChoiceError::Expired),
        });
        harness.run();
        harness.get_by_label_contains("1970-01-01 00:00:09 UTC is too old");
        assert!(harness.query_by_label(SAVE).is_none());
        assert!(
            harness
                .state_mut()
                .shell
                .take_capture_assignment()
                .is_none()
        );
        activate(&mut harness, action);
        if action != keep {
            assert!(
                harness
                    .state_mut()
                    .shell
                    .take_capture_assignment()
                    .is_none()
            );
            let field = harness.get_by_role_and_label(Role::TextInput, FIELD);
            assert_time_input(&harness, &field)?;

            activate(&mut harness, SAVE);
        }
    }
    let Some(LocalCommand::ConfirmCaptureTime {
        at: requested,
        check,
        ..
    }) = harness.state_mut().shell.take_capture_assignment()
    else {
        return Err("missing explicit local choice".into());
    };
    assert_eq!(requested, at);
    assert_eq!(check, CaptureTimeCheck::AcceptExpired(at));
    Ok(())
}

#[test]
fn an_outdated_queue_choice_is_rejected_without_an_uncertain_write_warning() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, CONFIRM);
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime { ticket, .. }) = shell.take_capture_assignment()
    else {
        return Err("missing time confirmation".into());
    };
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Err(CaptureChoiceError::Changed),
    });
    harness.run();
    harness.get_by_label("This choice no longer matches the queue. Nothing was saved. Restart Tallyline to reload the image.");
    assert!(harness.query_by_label(CONFIRM).is_none());
    assert!(harness.query_by_label(EDIT).is_none());
    assert!(
        harness
            .query_by_label_contains("Could not confirm the saved time")
            .is_none()
    );
    Ok(())
}

#[test]
fn repeating_enter_does_not_skip_the_image_whose_time_is_expired() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, EDIT);
    harness
        .get_by_role_and_label(Role::TextInput, FIELD)
        .set_text_value_accesskit("1970-01-01 00:00:09");
    harness.run();
    harness.key_down(Key::Enter);
    harness.step();
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::ConfirmCaptureTime { ticket, .. }) = shell.take_capture_assignment()
    else {
        return Err("missing time choice".into());
    };
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Err(CaptureChoiceError::Expired),
    });
    harness.key_down(Key::Enter);
    harness.step();
    harness.key_up(Key::Enter);
    harness.run();
    harness.get_by_label_contains("1970-01-01 00:00:09 UTC is too old");
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    harness
        .get_by_label("Keep this time for local review only")
        .focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, FIELD);
    assert_time_input(&harness, &field)?;

    Ok(())
}

fn assert_time_input(
    harness: &egui_kittest::Harness<'_, crate::Fixture>,
    field: &egui_kittest::Node<'_>,
) -> Result<(), String> {
    let value = "1970-01-01 00:00:09";
    assert!(field.is_focused());
    assert!(!field.accesskit_node().is_disabled());
    assert_eq!(field.accesskit_node().value().as_deref(), Some(value));
    let viewport = harness.ctx.input(|input| input.content_rect());
    assert!(viewport.contains_rect(field.rect()));
    assert!(field.rect().bottom() <= harness.get_by_label("Saved submissions: 0").rect().top());
    let (clip, text) = crate::control_paint::text_bounds(harness, value).ok_or("time text")?;
    assert!(field.rect().contains_rect(text));
    assert!(clip.contains_rect(text), "clip={clip:?} text={text:?}");
    Ok(())
}
