// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deliberate retry of one queue refusal.

use super::filters;
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::Path;
use std::time::UNIX_EPOCH;
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{
    BackgroundEvent, GameWitnessView, ImportIssue, ImportSelection, RetryFile, RetryLookup,
    RetryResult,
};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const LOOKUP: &str = "Review files set aside";
const PATH: &str = "Original file path";
const ACTION: &str = "Re-import file from folder 2";

fn queue(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    filters::add_two_folders(harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(BackgroundEvent::FolderImportAvailable);
    shell.show_submission_queue();
    harness.run();
    assert!(harness.state_mut().shell.take_retry_lookup().is_none());
    Ok(())
}

fn press(harness: &mut Harness<'_, Fixture>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).focus();
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, label);
    assert!(button.is_focused(), "{label}");
    assert!(
        harness
            .ctx
            .input(|input| input.content_rect())
            .contains_rect(button.rect()),
        "{label}"
    );
    harness.key_press(Key::Space);
    harness.run();
}

fn current(harness: &mut Harness<'_, Fixture>) -> Result<RetryLookup, String> {
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_folder_import().is_none());
    let lookup = shell.take_retry_lookup().ok_or("missing lookup")?;
    assert!(shell.take_retry_lookup().is_none());
    Ok(lookup)
}

fn refusal(lookup: &RetryLookup) -> Result<RetryFile, String> {
    let path = Path::new(
        lookup
            .folders
            .folders()
            .get(1)
            .ok_or("missing folder")?
            .location()
            .as_os_str(),
    )
    .join("private-image.png");
    Ok(RetryFile {
        id: CaptureId::from_sha256([9; 32]),
        path,
        size: 77,
        modified: UNIX_EPOCH,
        observed: Timestamp::from_millis(7),
        issue: ImportIssue::Interrupted,
    })
}

#[test]
fn the_queue_requires_an_explicit_lookup_before_a_retry() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    queue(&mut harness)?;
    press(&mut harness, LOOKUP);
    let lookup = current(&mut harness)?;
    assert!(lookup.after.is_none());
    let loading = harness.get_by_label("Checking the local register…");
    assert_eq!(loading.accesskit_node().live(), Live::Polite);
    let shown = refusal(&lookup)?;
    let event = BackgroundEvent::RefusalReviewed {
        ticket: lookup.ticket,
        result: RetryResult::Found {
            file: shown.clone(),
            folders: vec![1],
        },
    };
    assert!(!format!("{event:?}").contains("private-image.png"));
    harness.state_mut().shell.receive(event);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PATH)
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Re-import file from folder 1")
            .is_none()
    );
    press(&mut harness, "Show original path");
    let path = harness.get_by_role_and_label(Role::TextInput, PATH);
    assert_eq!(
        path.accesskit_node().value().as_deref(),
        shown.path.to_str()
    );
    press(&mut harness, "Hide original path");
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PATH)
            .is_none()
    );
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    press(&mut harness, ACTION);
    let request = harness
        .state_mut()
        .shell
        .take_folder_import()
        .ok_or("missing retry")?;
    let ImportSelection::Retry { folder, file } = request.selection else {
        return Err("unrelated import".into());
    };
    assert_eq!(Some(&folder), lookup.folders.folders().get(1));
    assert_eq!(*file, shown);
    let cancel = "Cancel re-import from folder 2";
    assert!(
        harness
            .get_by_role_and_label(Role::Button, cancel)
            .is_focused()
    );
    for name in [LOOKUP, "Next file set aside", "Close file review"] {
        assert!(
            harness
                .get_by_role_and_label(Role::Button, name)
                .accesskit_node()
                .is_disabled()
        );
    }
    assert!(!request.ticket.cancelled());
    harness.key_press(Key::Space);
    harness.run();
    assert!(request.ticket.cancelled());
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    use tallyline_ui::api::model::{ImportState, ImportSummary};
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(ImportSummary {
            state: ImportState::Cancelled,
            imported: 0,
            skipped: 0,
            older: 0,
            issues: Default::default(),
        }));
    harness.run();
    assert!(harness.query_by_label(ACTION).is_none());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, LOOKUP)
            .is_focused()
    );
    Ok(())
}

#[test]
fn the_register_cursor_and_delayed_results_never_reveal_the_previous_path() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
    queue(&mut harness)?;
    press(&mut harness, LOOKUP);
    let first = current(&mut harness)?;
    let file = refusal(&first)?;
    let id = file.id;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: first.ticket,
            result: RetryResult::Found {
                file,
                folders: Vec::new(),
            },
        });
    harness.run();
    assert!(harness.query_by_label(ACTION).is_none());
    harness.get_by_label(
        "Enable the original folder in Settings and check its file types and subfolders.",
    );
    press(&mut harness, "Show original path");
    press(&mut harness, "Next file set aside");
    let next = current(&mut harness)?;
    assert_eq!(next.after, Some(id));
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Close file review")
            .is_focused()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PATH)
            .is_none()
    );
    press(&mut harness, "Close file review");
    assert!(next.ticket.cancelled());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, LOOKUP)
            .is_focused()
    );
    press(&mut harness, LOOKUP);
    let restart = current(&mut harness)?;
    assert_eq!(restart.after, None);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: next.ticket,
            result: RetryResult::Unavailable,
        });
    harness.run();
    harness.get_by_label("Checking the local register…");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: restart.ticket,
            result: RetryResult::End,
        });
    harness.run();
    harness.get_by_label("No further files to re-import.");
    Ok(())
}

#[test]
fn a_german_queue_conceals_the_path_on_navigation_and_warns_on_lookup_failure() -> Result<(), String>
{
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
    queue(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let german = Catalogue::german().map_err(|error| error.to_string())?;
    let lookup = german.text("queue.retry_review");
    let path = german.text("queue.retry_original");
    press(&mut harness, lookup);
    let request = current(&mut harness)?;
    let file = refusal(&request)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: request.ticket,
            result: RetryResult::Found {
                file,
                folders: vec![1],
            },
        });
    harness.run();
    press(&mut harness, german.text("queue.retry_show"));
    harness.get_by_role_and_label(Role::TextInput, path);
    let id = harness
        .get_by_role_and_label(Role::Group, lookup)
        .get_by(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.contains('2') && label != ACTION)
        })
        .accesskit_node()
        .id();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::English),
        ));
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, ACTION)
            .accesskit_node()
            .id(),
        id
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    harness.state_mut().shell.show_settings();
    harness.run();
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    assert!(harness.query_by_label(path).is_none());
    press(&mut harness, lookup);
    let request = current(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: request.ticket,
            result: RetryResult::Unavailable,
        });
    harness.run();
    harness.get_by_label(german.text("queue.retry_unavailable"));
    press(&mut harness, german.text("queue.retry_close"));
    Ok(())
}

#[test]
fn finishing_a_retry_leaves_focus_on_an_unrelated_control() -> Result<(), String> {
    use tallyline_ui::api::model::{ImportState, ImportSummary};

    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
    queue(&mut harness)?;
    press(&mut harness, LOOKUP);
    let lookup = current(&mut harness)?;
    let file = refusal(&lookup)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::RefusalReviewed {
            ticket: lookup.ticket,
            result: RetryResult::Found {
                file,
                folders: vec![1],
            },
        });
    harness.run();
    press(&mut harness, ACTION);
    let request = harness
        .state_mut()
        .shell
        .take_folder_import()
        .ok_or("missing retry")?;
    let settings = "Settings";
    harness.get_by_label(settings).focus();
    harness.run();
    assert!(harness.get_by_label(settings).is_focused());
    assert!(!request.ticket.cancelled());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(ImportSummary {
            state: ImportState::Complete,
            imported: 1,
            skipped: 0,
            older: 0,
            issues: Default::default(),
        }));
    harness.run();
    assert!(harness.get_by_label(settings).is_focused());
    Ok(())
}
