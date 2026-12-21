// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report-wide version warnings stay independent of the selected source page.

use super::super::super::published;
use super::{UiLanguage, activate, open, open_with, settings};
use egui::accesskit::Live;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_workflows::api::model::OcrVersion;

const CHECK: &str =
    "Check the report version. The saved times do not identify a single game version.";

#[test]
fn confirmed_pages_can_still_require_a_version_check_for_the_report() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        let [first, second] = draft.pages.as_mut_slice() else {
            return Err("two pages".into());
        };
        first.version = OcrVersion::Certain("4.9".into());
        second.version = OcrVersion::Certain("4.10".into());
        Ok(())
    })?;
    harness.get_by_label("Game version confirmed · 4.9");
    assert_eq!(
        harness.get_by_label(CHECK).accesskit_node().live(),
        Live::Polite
    );
    harness.state_mut().shell.receive(published(110, "4.10"));
    harness.run();
    activate(&mut harness, "Next source page");
    harness.get_by_label("Game version confirmed · 4.10");
    harness.get_by_label(CHECK);
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let german = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    harness.get_by_label(german.text("home.ocr_version_check"));
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn a_new_patch_keeps_the_saved_version_and_names_the_latest_observation() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        for page in &mut draft.pages {
            page.version = OcrVersion::Certain("4.9".into());
        }
        Ok(())
    })?;
    let saved = "Saved report version · 4.9";
    let changed = "Check the report version. UEX last reported 4.10 for this environment.";
    harness.get_by_label(saved);
    harness.get_by_label("Waiting for version data for this environment.");
    harness.state_mut().shell.receive(published(110, "4.10"));
    harness.run();
    harness.get_by_label(saved);
    assert_eq!(
        harness.get_by_label(changed).accesskit_node().live(),
        Live::Polite
    );
    harness.state_mut().shell.receive(published(109, "4.9"));
    harness.run();
    let clock = "The game version history could not be updated. Check the system clock and \
                 refresh reference data.";
    harness.get_by_label(clock);
    harness.get_by_label(changed);
    harness.get_by_label(saved);
    harness.state_mut().shell.receive(published(120, "4.9"));
    harness.run();
    harness.get_by_label(saved);
    assert!(harness.query_by_label(changed).is_none());
    assert!(harness.query_by_label(clock).is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    Ok(())
}

#[test]
fn the_latest_fetch_cannot_overwrite_unknown_or_provisional_evidence() -> Result<(), String> {
    let mut harness = open()?;
    harness.state_mut().shell.receive(published(110, "4.10"));
    harness.run();
    harness.get_by_label(
        "A game version is missing from the saved evidence. Check the report before release.",
    );
    let mut provisional = open_with(|draft| {
        let [first, second] = draft.pages.as_mut_slice() else {
            return Err("two pages".into());
        };
        first.version = OcrVersion::Provisional("4.9".into());
        second.version = OcrVersion::Certain("4.9".into());
        Ok(())
    })?;
    provisional.state_mut().shell.receive(published(110, "4.9"));
    provisional.run();
    provisional.get_by_label("Provisional report version at save time · 4.9");
    provisional.state_mut().shell.receive(published(120, ""));
    provisional.run();
    let blocked = "UEX has no published version for this environment. Release is blocked.";
    provisional.get_by_label(blocked);
    provisional.state_mut().shell.receive(published(90, "4.9"));
    provisional.run();
    provisional.get_by_label(blocked);
    Ok(())
}

#[test]
fn the_keyboard_choice_is_bound_to_the_shown_patch_and_never_queues_submission()
-> Result<(), String> {
    use tallyline_shared_kernel::api::model::Timestamp;
    use tallyline_ui::api::model::BackgroundEvent;
    use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

    let prepare = |draft: &mut super::OcrDraft| {
        for page in &mut draft.pages {
            page.version = OcrVersion::Provisional("4.9".into());
        }
        Ok(())
    };
    let mut harness = open_with(prepare)?;
    let confirm = "Use game version 4.10 for this draft";
    let success = "Selected report version · 4.10";
    let shell = &mut harness.state_mut().shell;
    shell.receive(published(5, "4.9"));
    shell.receive(published(20, "4.10"));
    harness.run();
    harness.get_by_label(confirm);
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, confirm);
    let shell = &mut harness.state_mut().shell;
    let first = shell.take_ocr_decision().ok_or("missing selection")?;
    assert!(shell.take_ocr_decision().is_none());
    let now = Timestamp::from_seconds(4612);
    shell.receive(settings(UiLanguage::German));
    harness.run();
    let german = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    harness.get_by_label(german.text("home.ocr_version_saving"));
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::English));
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: now,
        result: Err(OcrDraftError::Conflict),
    });
    harness.run();
    harness.get_by_label(
        "Could not save the game version. Check the draft and version history again.",
    );
    assert!(harness.get_by_label(confirm).is_focused());
    activate(&mut harness, confirm);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("retry")?;
    let OcrDecision::ConfirmVersion(selected) = request.decision() else {
        return Err("wrong decision".into());
    };
    assert_eq!(selected.label(), "4.10");
    assert_eq!(selected.since(), Timestamp::from_seconds(20));
    let mut saved = super::saved(request.shown.id)?;
    saved.pages.push(super::page(2)?);
    prepare(&mut saved)?;
    saved.review.revision = 1;
    saved.review.version = Some(selected.clone());
    shell.receive(BackgroundEvent::OcrDecisionSaved {
        ticket: first.ticket,
        checked: now,
        result: Err(OcrDraftError::Invalid),
    });
    harness.run();
    let pending = harness.get_by_label(confirm);
    assert!(pending.is_focused());
    assert!(pending.accesskit_node().data().is_busy());
    assert!(harness.query_by_label(success).is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: now,
            result: Ok(saved),
        });
    harness.run();
    assert_eq!(
        harness.get_by_label(success).accesskit_node().live(),
        Live::Polite
    );
    assert!(harness.get_by_label("Enter an earlier time").is_focused());
    assert!(harness.query_by_label(confirm).is_none());
    harness.get_by_label("Provisional report version at save time · 4.9");
    harness.state_mut().shell.receive(published(30, "4.11"));
    harness.run();
    assert!(harness.query_by_label(success).is_none());
    assert!(
        harness
            .query_by_label("Use game version 4.11 for this draft")
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn a_saved_choice_replaces_the_warning_until_the_next_patch() -> Result<(), String> {
    use tallyline_shared_kernel::api::model::Timestamp;
    use tallyline_workflows::api::model::OcrVersionApproval;

    let mut harness = open_with(|draft| {
        draft.review.version = Some(
            OcrVersionApproval::restore("4.10".into(), Timestamp::from_seconds(20))
                .map_err(|_| "version")?,
        );
        Ok(())
    })?;
    let warning =
        "A game version is missing from the saved evidence. Check the report before release.";
    harness.get_by_label(warning);
    let shell = &mut harness.state_mut().shell;
    shell.receive(published(5, "4.9"));
    shell.receive(published(20, "4.10"));
    harness.run();
    harness.get_by_label("Selected report version · 4.10");
    assert!(harness.query_by_label(warning).is_none());
    harness.state_mut().shell.receive(published(30, "4.11"));
    harness.run();
    harness.get_by_label(warning);
    Ok(())
}

#[test]
fn matching_observations_can_confirm_a_provisional_version_without_a_choice() -> Result<(), String>
{
    let mut harness = open_with(|draft| {
        for page in &mut draft.pages {
            page.version = OcrVersion::Provisional("4.9".into());
        }
        Ok(())
    })?;
    let resolved = "Version confirmed by later observations · 4.9";
    harness.state_mut().shell.receive(published(5, "4.9"));
    harness.run();
    assert!(harness.query_by_label(resolved).is_none());
    harness.state_mut().shell.receive(published(20, "4.9"));
    harness.run();
    harness.get_by_label(resolved);
    assert!(
        harness
            .query_by_label("Use game version 4.9 for this draft")
            .is_none()
    );
    Ok(())
}
