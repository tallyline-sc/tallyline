// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Observation time and per-page evidence survive page changes and reference refreshes.

use super::super::super::{at_time, published};
use super::{UiLanguage, activate, open, open_with, settings};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::FolderEvidence;
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::model::{AgeConfirmation, ObservationAgeSettings, Timestamp};
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError, OcrEarlier, OcrVersion};

#[test]
fn an_old_observation_needs_an_explicit_age_decision_for_this_draft() -> Result<(), String> {
    let mut harness = open()?;
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, "Confirm observation age");
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("missing age decision")?;
    assert_eq!(request.shown.id, super::ReportId(31));
    assert!(matches!(
        request.decision(),
        OcrDecision::ConfirmAge(settings) if settings == ObservationAgeSettings::baseline()
    ));
    assert!(shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn age_renewal_uses_the_current_ticket_and_the_last_valid_millisecond() -> Result<(), String> {
    let mut harness = open()?;
    let confirm = "Confirm observation age";
    activate(&mut harness, confirm);
    let shell = &mut harness.state_mut().shell;
    let first = shell.take_ocr_decision().ok_or("missing first decision")?;
    let now = Timestamp::from_millis(4_612_250);
    let mut draft = super::saved(first.shown.id)?;
    draft.pages.push(super::page(2)?);
    draft.review.revision = 1;
    draft.review.age = Some(
        AgeConfirmation::new(Timestamp::from_seconds(10), now)
            .map_err(|error| format!("{error:?}"))?,
    );
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: now,
        result: Ok(draft),
    });
    shell.receive(BackgroundEvent::OcrAgeChecked {
        ticket: first.ticket,
        checked: Timestamp::from_millis(8_212_250),
    });
    harness.run();
    harness.get_by_label("Age confirmation valid until 1970-01-01 02:16:52.250 UTC");
    assert!(harness.query_by_label(confirm).is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrAgeChecked {
            ticket: first.ticket,
            checked: Timestamp::from_millis(8_212_251),
        });
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, confirm);
    let shell = &mut harness.state_mut().shell;
    let next = shell.take_ocr_decision().ok_or("missing age renewal")?;
    assert_ne!(first.ticket, next.ticket);
    assert_eq!(next.shown.review.revision, 1);
    shell.receive(BackgroundEvent::OcrAgeChecked {
        ticket: first.ticket,
        checked: Timestamp::from_seconds(90_000),
    });
    harness.run();
    assert!(
        harness
            .query_by_label("The observation is too old to release.")
            .is_none()
    );
    Ok(())
}

#[test]
fn an_earlier_observation_keeps_the_source_time_and_uses_its_own_version() -> Result<(), String> {
    let mut harness = open()?;
    let field = "Earlier observation time (UTC)";
    let apply = "Save earlier time";
    activate(&mut harness, "Enter an earlier time");
    for invalid in [
        "1970-02-31 00:00:01",
        "1970-01-01 00:00:10",
        "1970-01-01 00:00:11",
    ] {
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .set_text_value_accesskit(invalid);
        harness.run();
        activate(&mut harness, apply);
        assert!(harness.state_mut().shell.take_ocr_decision().is_none());
        let entry = harness.get_by_role_and_label(Role::TextInput, field);
        assert!(entry.accesskit_node().data().error_message().is_some());
    }
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .set_text_value_accesskit("1970-01-01 00:00:09");
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, apply);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("missing time change")?;
    let earlier = Timestamp::from_seconds(9);
    assert!(matches!(request.decision(), OcrDecision::ObserveEarlier(at) if at == earlier));
    let mut draft = super::saved(request.shown.id)?;
    draft.pages.push(super::page(2)?);
    draft.review.revision = 1;
    draft.review.earlier = Some(OcrEarlier {
        time: earlier,
        version: OcrVersion::Provisional("4.10.2".into()),
        recorded_expired: false,
    });
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: request.ticket,
        checked: Timestamp::from_seconds(4_615),
        result: Ok(draft),
    });
    harness.run();
    harness.get_by_label("Oldest capture · 1970-01-01 00:00:10 UTC");
    harness.get_by_label("Your observation time · 1970-01-01 00:00:09 UTC");
    harness.get_by_label("Provisional game version · 4.10.2");
    Ok(())
}

#[test]
fn a_held_key_cannot_turn_a_retry_into_a_permanent_release_block() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, "Enter an earlier time");
    harness
        .get_by_role_and_label(Role::TextInput, "Earlier observation time (UTC)")
        .set_text_value_accesskit("1970-01-01 00:00:09");
    harness.run();
    harness.key_down(Key::Enter);
    harness.step();
    let shell = &mut harness.state_mut().shell;
    let first = shell.take_ocr_decision().ok_or("missing time change")?;
    let time = Timestamp::from_seconds(9);
    assert!(matches!(first.decision(), OcrDecision::ObserveEarlier(at) if at == time));
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: Timestamp::from_millis(86_409_001),
        result: Err(OcrDraftError::Invalid),
    });
    for _ in 0..2 {
        harness.key_down(Key::Enter);
        harness.step();
        assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    }
    harness.key_up(Key::Enter);
    harness.run();
    harness.get_by_label(
        "This time is too old for release. Saving it will permanently block release of this draft.",
    );
    harness
        .get_by_role_and_label(Role::TextInput, "Earlier observation time (UTC)")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(harness.get_by_label("Save earlier time").is_focused());
    activate(&mut harness, "Save earlier time");
    let explicit = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("missing explicit choice")?;
    assert!(matches!(explicit.decision(), OcrDecision::RecordExpired(at) if at == time));
    let mut saved = super::saved(explicit.shown.id)?;
    saved.pages.push(super::page(2)?);
    let mut history = tallyline_game::api::GameVersionHistory::default();
    history
        .observe(time, "4.9", None)
        .map_err(|error| format!("{error:?}"))?;
    saved
        .decide(
            &explicit.shown,
            explicit.decision(),
            Timestamp::from_millis(86_409_001),
            || Ok(history),
        )
        .map_err(|error| format!("{error:?}"))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: explicit.ticket,
            checked: Timestamp::from_millis(86_409_000),
            result: Ok(saved),
        });
    harness.run();
    harness.get_by_label("The observation is too old to release.");
    assert!(harness.query_by_label("Confirm observation age").is_none());
    assert!(harness.query_by_label("Enter an earlier time").is_none());
    assert!(
        harness
            .query_by_label("Edit price for commodity 42")
            .is_none()
    );
    Ok(())
}

#[test]
fn a_failed_time_change_keeps_the_input_for_an_explicit_retry() -> Result<(), String> {
    let mut harness = open()?;
    let field = "Earlier observation time (UTC)";
    let apply = "Save earlier time";
    let edit = "Enter an earlier time";
    let value = "1970-01-01 00:00:08";
    activate(&mut harness, edit);
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .set_text_value_accesskit(value);
    harness.run();
    activate(&mut harness, apply);
    let shell = &mut harness.state_mut().shell;
    let first = shell.take_ocr_decision().ok_or("missing time change")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: Timestamp::from_seconds(4_615),
        result: Err(OcrDraftError::Unavailable),
    });
    harness.run();
    let failure = "Could not verify the saved decision. Reopen this draft to check it.";
    harness.get_by_label(failure);
    let input = harness.get_by_role_and_label(Role::TextInput, field);
    assert_eq!(input.accesskit_node().value().as_deref(), Some(value));
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, apply);
    let shell = &mut harness.state_mut().shell;
    let retry = shell.take_ocr_decision().ok_or("missing explicit retry")?;
    assert_ne!(first.ticket, retry.ticket);
    assert!(matches!(
        retry.decision(),
        OcrDecision::ObserveEarlier(at) if at == Timestamp::from_seconds(8)
    ));
    harness.run();
    assert!(harness.query_by_label(failure).is_none());
    Ok(())
}

#[test]
fn the_oldest_time_covers_the_group_and_each_page_keeps_its_own_version() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        let oldest = Timestamp::from_seconds(7);
        let [first, second] = draft.pages.as_mut_slice() else {
            return Err("expected two pages".into());
        };
        first.version = OcrVersion::Uncertain("4.10.2".into(), Some("4.10.3".into()));
        let time = second.image.origin().time.confirm(oldest).ok_or("time")?;
        let evidence = FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        };
        let BackgroundEvent::CaptureImported(confirmed) = at_time(2, evidence, time) else {
            return Err("expected a confirmed capture".into());
        };
        second.image = confirmed;
        second.version = OcrVersion::Certain("4.10.2".into());
        draft.observed_at = CaptureInstant::Certain(oldest);
        Ok(())
    })?;
    harness.state_mut().shell.receive(published(110, "4.10.4"));
    harness.run();
    harness.get_by_label("Oldest capture · 1970-01-01 00:00:07 UTC");
    harness.get_by_label("Saved on 1970-01-01 00:01:40 UTC");
    harness.get_by_label("Source at save time · LIVE · UEX LIVE");
    harness.get_by_label("Time from the file name");
    harness.get_by_label("1970-01-01 00:00:10 UTC");
    let warning = "Check the capture time before releasing the report.";
    assert!(harness.query_by_label(warning).is_none());
    harness.get_by_label("Channel detected from the folder path");
    harness.get_by_label("Check which game version was active · 4.10.2 or 4.10.3");
    activate(&mut harness, "Next source page");
    harness.get_by_label("Time confirmed by you");
    harness.get_by_label("1970-01-01 00:00:07 UTC");
    harness.get_by_label("Game version confirmed · 4.10.2");
    assert!(harness.query_by_label(warning).is_none());
    assert!(
        harness
            .query_by_label("One or more capture times still need checking.")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(())
}

#[test]
fn a_later_refresh_does_not_turn_provisional_evidence_into_confirmation() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        let first = draft.pages.first_mut().ok_or("missing source")?;
        first.version = OcrVersion::Provisional("4.10.2".into());
        Ok(())
    })?;
    harness.state_mut().shell.receive(published(110, "4.10.2"));
    harness.run();
    harness.get_by_label("Provisional game version · 4.10.2");
    assert!(
        harness
            .query_by_label("Game version confirmed · 4.10.2")
            .is_none()
    );
    Ok(())
}

#[test]
fn missing_version_evidence_describes_the_saved_draft_in_the_selected_language()
-> Result<(), String> {
    let mut harness = open()?;
    harness.get_by_label("No game version was available when this draft was saved.");
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let label = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_observed",
        &[("time", "01.01.1970 00:00:10 UTC")],
    )
    .ok_or("missing observation time")?;
    harness.get_by_label(&label);
    Ok(())
}

#[test]
fn an_expired_draft_stays_readable_without_new_decisions() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, "Confirm observation age");
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("missing decision")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: request.ticket,
        checked: Timestamp::from_millis(86_410_001),
        result: Err(OcrDraftError::Invalid),
    });
    harness.run();
    harness.get_by_label("The observation is too old to release.");
    assert!(harness.query_by_label("Enter an earlier time").is_none());
    assert!(harness.query_by_label("Confirm observation age").is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn the_draft_stays_open_until_the_local_decision_is_acknowledged() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, "Confirm observation age");
    let request = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("time")?;
    harness.run();
    let close = "Close OCR draft 31";
    assert!(harness.get_by_label(close).accesskit_node().is_disabled());
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: request.ticket,
        checked: Timestamp::from_seconds(4_612),
        result: Err(OcrDraftError::Conflict),
    });
    harness.run();
    harness.get_by_label("Could not verify the saved decision. Reopen this draft to check it.");
    activate(&mut harness, close);
    harness.get_by_label("Inspect OCR draft 31");
    Ok(())
}

#[test]
fn retrying_an_age_confirmation_requires_a_fresh_key_press() -> Result<(), String> {
    let mut harness = open()?;
    let confirm = "Confirm observation age";
    harness.get_by_label(confirm).focus();
    harness.run();
    harness.key_down(Key::Enter);
    harness.step();
    let shell = &mut harness.state_mut().shell;
    let first = shell
        .take_ocr_decision()
        .ok_or("missing first confirmation")?;
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: Timestamp::from_seconds(4_615),
        result: Err(OcrDraftError::Unavailable),
    });
    harness.key_down(Key::Enter);
    harness.step();
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    harness.key_up(Key::Enter);
    harness.run();
    activate(&mut harness, confirm);
    let next = harness
        .state_mut()
        .shell
        .take_ocr_decision()
        .ok_or("missing retry")?;
    assert_ne!(first.ticket, next.ticket);
    Ok(())
}

#[test]
fn undo_does_not_restore_a_discarded_observation_time() -> Result<(), String> {
    let mut harness = open()?;
    let edit = "Enter an earlier time";
    let field = "Earlier observation time (UTC)";
    activate(&mut harness, edit);
    harness
        .get_by_label(field)
        .set_text_value_accesskit("1970-01-01 00:00:06");
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    activate(&mut harness, edit);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    harness.run();
    assert!(
        harness
            .get_by_label(field)
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}
