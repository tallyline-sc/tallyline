// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session folders selected through the drawn preview.

use crate::Fixture;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{EnvironmentChoice, ImportCutoff, WatchedFolder};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::{FolderLocation, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, FolderEstimate, FolderTicket};

pub(super) fn preview(
    harness: &mut Harness<'_, Fixture>,
) -> Result<(FolderTicket, WatchedFolder), String> {
    preview_channel(harness, None)
}

pub(super) fn preview_channel(
    harness: &mut Harness<'_, Fixture>,
    channel: Option<GameEnvironment>,
) -> Result<(FolderTicket, WatchedFolder), String> {
    preview_at(
        harness,
        channel,
        ImportCutoff::newer_than(Timestamp::from_seconds(60)),
    )
}

pub(super) fn preview_at(
    harness: &mut Harness<'_, Fixture>,
    channel: Option<GameEnvironment>,
    cutoff: ImportCutoff,
) -> Result<(FolderTicket, WatchedFolder), String> {
    harness
        .get_by_role_and_label(Role::Button, "Preview files")
        .click_accesskit();
    harness.run();
    let query = super::request(harness)?;
    let location =
        FolderLocation::from_resolved(query.directory.clone().into(), query.directory.into())
            .ok_or("expected an absolute directory")?;
    let folder = WatchedFolder::at_cutoff(location, cutoff).with_selection(query.selection);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: query.ticket.clone(),
            result: Ok(FolderEstimate {
                counts: cutoff.preview(),
                channel,
                links: 0,
                unavailable: 0,
                invalid_times: 0,
                changed: 0,
            }),
        });
    harness.run();
    Ok((query.ticket, folder))
}

pub(super) fn add(
    harness: &mut Harness<'_, Fixture>,
    ticket: FolderTicket,
    folder: WatchedFolder,
) -> Result<(), String> {
    confirm(harness, &ticket)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderConfirmed {
            ticket,
            result: Ok(folder),
        });
    harness.run();
    Ok(())
}

pub(super) fn confirm(
    harness: &mut Harness<'_, Fixture>,
    ticket: &FolderTicket,
) -> Result<(), String> {
    harness
        .get_by_role_and_label(Role::Button, "Add folder for this session")
        .click_accesskit();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let check = shell
        .take_folder_confirmation()
        .ok_or("expected a confirmation")?;
    assert!(check.same_scan(ticket));
    assert!(shell.take_folder_confirmation().is_none());
    Ok(())
}

#[test]
fn confirmation_preserves_the_preview_bound_and_the_chosen_channel() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = preview(&mut harness)?;
    harness
        .get_by_role_and_label(Role::RadioButton, "HOTFIX")
        .click_accesskit();
    harness.run();
    assert!(
        harness
            .state_mut()
            .shell
            .take_folder_confirmation()
            .is_none()
    );
    confirm(&mut harness, &ticket)?;
    let shell = &mut harness.state_mut().shell;
    assert!(shell.capture_folders().folders().is_empty());
    shell.receive(BackgroundEvent::FolderConfirmed {
        ticket,
        result: Ok(folder.clone()),
    });
    harness.run();
    assert_eq!(
        harness.state().shell.capture_folders().folders(),
        &[folder.with_environment(EnvironmentChoice::Fixed(GameEnvironment::Hotfix))]
    );
    harness.get_by_role_and_label(Role::Label, "Folder added for this session.");
    Ok(())
}

#[test]
fn onboarding_and_settings_share_a_session_list_without_importing_or_saving() -> Result<(), String>
{
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.leave_settings();
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Folders for this session");
    super::enter_folder(&mut harness);
    let (ticket, folder) = preview(&mut harness)?;
    add(&mut harness, ticket, folder)?;
    harness.get_by_role_and_label(Role::Group, "Folder 1");
    harness.get_by_role_and_label(Role::Label, "Automatic import off");
    harness
        .get_by_role_and_label(Role::Button, "Disable folder 1")
        .click_accesskit();
    harness.run();
    assert_eq!(harness.state().shell.capture_folders().active().count(), 0);
    harness.state_mut().shell.show_settings();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Import disabled");
    harness
        .get_by_role_and_label(Role::Button, "Enable folder 1")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Disable folder 1")
            .is_focused()
    );
    assert_eq!(harness.state().shell.capture_folders().active().count(), 1);
    harness
        .get_by_role_and_label(Role::Button, "Remove folder 1")
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "No folders added.");
    assert!(
        harness
            .query_by_role_and_label(Role::Label, "Folder added for this session.")
            .is_none()
    );
    assert!(harness.state().shell.capture_folders().folders().is_empty());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_private_path_requires_inspection_and_removal_returns_focus_to_the_preview()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = preview(&mut harness)?;
    let path = folder.location().as_os_str().to_owned();
    confirm(&mut harness, &ticket)?;
    let event = BackgroundEvent::FolderConfirmed {
        ticket,
        result: Ok(folder),
    };
    assert!(!format!("{event:?}").contains("private-folder"));
    harness.state_mut().shell.receive(event);
    harness.run();
    let entry = harness.get_by_role_and_label(Role::Group, "Folder 1");
    assert!(entry.query_by_role(Role::TextInput).is_none());
    entry
        .get_by_role_and_label(Role::Button, "Show path for folder 1")
        .click_accesskit();
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, "Path for folder 1");
    assert_eq!(input.accesskit_node().value().as_deref(), path.to_str());
    assert!(input.accesskit_node().is_read_only());
    harness
        .get_by_role_and_label(Role::Button, "Hide path for folder 1")
        .click_accesskit();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Group, "Folder 1")
            .query_by_role(Role::TextInput)
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Show path for folder 1")
        .click_accesskit();
    harness.run();
    harness.state_mut().shell.leave_settings();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Path for folder 1")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Remove folder 1")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Preview files")
            .is_focused()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn edits_cancel_a_recheck_and_delayed_results_cannot_replace_the_latest_folder()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = preview(&mut harness)?;
    confirm(&mut harness, &ticket)?;
    harness
        .get_by_role_and_label(Role::CheckBox, "Include subfolders")
        .click_accesskit();
    harness.run();
    assert!(ticket.cancelled());
    let (next, recursive) = preview(&mut harness)?;
    confirm(&mut harness, &next)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::FolderConfirmed {
        ticket,
        result: Ok(folder),
    });
    assert!(shell.capture_folders().folders().is_empty());
    shell.receive(BackgroundEvent::FolderConfirmed {
        ticket: next,
        result: Ok(recursive.clone()),
    });
    harness.run();
    super::enter_folder(&mut harness);
    let (duplicate, same_folder) = preview(&mut harness)?;
    add(&mut harness, duplicate, same_folder)?;
    harness.get_by_role_and_label(Role::Label, "This folder is already in the list.");
    assert_eq!(
        harness.state().shell.capture_folders().folders(),
        &[recursive]
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}
