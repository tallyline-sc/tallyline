// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session access checks from the shared folder panel.

use super::management;
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, FolderAccess, FolderTicket};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

fn add(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    super::enter_folder(harness);
    finish_add(harness)
}

fn finish_add(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    let (ticket, folder) = management::preview(harness)?;
    management::add(harness, ticket, folder)?;
    assert!(harness.state_mut().shell.take_folder_check().is_none());
    Ok(())
}

pub(super) fn request(harness: &mut Harness<'_, Fixture>) -> Result<FolderTicket, String> {
    harness
        .get_by_role_and_label(Role::Button, "Check folder 1")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let check = shell
        .take_folder_check()
        .ok_or("expected an explicit access check")?;
    assert_eq!(
        Some(&check.folder),
        shell.capture_folders().folders().first()
    );
    assert!(shell.take_folder_check().is_none());
    Ok(check.ticket)
}

#[test]
fn the_folder_stays_configured_while_its_access_changes_without_stealing_focus()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    add(&mut harness)?;
    let ticket = request(&mut harness)?;
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Cancel check for folder 1")
            .is_focused()
    );
    harness
        .get_by_role_and_label(Role::TextInput, "Screenshot folder")
        .focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket,
            access: FolderAccess::Missing,
        });
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Screenshot folder")
            .is_focused()
    );
    let missing = "Folder 1 · Folder missing · Check the path";
    let label = harness.get_by_role_and_label(Role::Label, missing);
    assert_eq!(label.accesskit_node().live(), Live::Polite);
    assert_eq!(harness.state().shell.capture_folders().active().count(), 1);
    let next = request(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket: next,
            access: FolderAccess::Available,
        });
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Folder 1 · Folder accessible at last check");
    assert!(harness.query_by_label(missing).is_none());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Check folder 1")
            .is_focused()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn cancelling_or_deferring_a_check_preserves_the_last_failure_and_ignores_late_replies()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    add(&mut harness)?;
    let ticket = request(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket,
            access: FolderAccess::Denied,
        });
    harness.run();
    let denied = "Access denied · Check folder permissions";
    harness.get_by_role_and_label(
        Role::Label,
        "Folder 1 · Access denied · Check folder permissions",
    );
    let stale = request(&mut harness)?;
    harness
        .get_by_role_and_label(Role::Button, "Cancel check for folder 1")
        .click_accesskit();
    harness.run();
    assert!(stale.cancelled());
    harness.get_by_role_and_label(Role::Label, "Folder 1 · Folder check cancelled.");
    harness.get_by_role_and_label(Role::Label, denied);
    let next = request(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket: stale,
            access: FolderAccess::Available,
        });
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Cancel check for folder 1");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket: next,
            access: FolderAccess::Busy,
        });
    harness.run();
    harness.get_by_role_and_label(
        Role::Label,
        "Folder 1 · Folder check unavailable · Try again shortly",
    );
    harness.get_by_role_and_label(Role::Label, denied);
    assert!(
        harness
            .query_by_label("Folder 1 · Folder accessible at last check")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Folder 1 · Folder check cancelled.")
            .is_none()
    );
    Ok(())
}

#[test]
fn the_live_result_names_the_folder_and_repeats_even_if_access_has_not_changed()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    add(&mut harness)?;
    for _ in 0..2 {
        let ticket = request(&mut harness)?;
        let progress = harness.get_by_role_and_label(Role::Label, "Folder 1 · Checking folder…");
        let id = progress.accesskit_node().id();
        assert_eq!(progress.accesskit_node().live(), Live::Polite);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::FolderChecked {
                ticket,
                access: FolderAccess::Changed,
            });
        harness.run();
        let reply = harness.get_by_role_and_label(
            Role::Label,
            "Folder 1 · Folder target changed · Review the path",
        );
        assert_eq!(reply.accesskit_node().id(), id);
        assert_eq!(reply.accesskit_node().live(), Live::Polite);
    }
    let pending = request(&mut harness)?;
    harness
        .get_by_role_and_label(Role::Button, "Show path for folder 1")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Path for folder 1")
        .focus();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::FolderChecked {
        ticket: pending,
        access: FolderAccess::Available,
    });
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Path for folder 1")
            .is_focused()
    );
    let last = request(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsStopped(
            BackgroundFailure::StorageUnavailable,
        ));
    harness.run();
    assert!(last.cancelled());
    harness.get_by_role_and_label(
        Role::Label,
        "Folder 1 · Folder check stopped · Restart Tallyline",
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Check folder 1")
            .accesskit_node()
            .is_disabled()
    );
    Ok(())
}

#[test]
fn results_follow_the_selected_target_across_renumbering_but_not_removal() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    add(&mut harness)?;
    let another = if cfg!(windows) {
        r"D:\another"
    } else {
        "/another"
    };
    super::enter_path(&mut harness, another);
    finish_add(&mut harness)?;
    harness
        .get_by_role_and_label(Role::Button, "Disable folder 2")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Check folder 2")
        .click_accesskit();
    harness.run();
    let check = harness
        .state_mut()
        .shell
        .take_folder_check()
        .ok_or("expected check for disabled entry")?;
    assert!(!check.folder.enabled());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Check folder 1")
            .accesskit_node()
            .is_disabled()
    );
    harness
        .get_by_role_and_label(Role::Button, "Remove folder 1")
        .click_accesskit();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderChecked {
            ticket: check.ticket,
            access: FolderAccess::Missing,
        });
    harness.run();
    harness
        .get_by_role_and_label(Role::Group, "Folder 1")
        .get_by_label("Folder 1 · Folder missing · Check the path");
    let ticket = request(&mut harness)?;
    harness
        .get_by_role_and_label(Role::Button, "Remove folder 1")
        .click_accesskit();
    harness.run();
    assert!(ticket.cancelled());
    super::enter_path(&mut harness, another);
    finish_add(&mut harness)?;
    let next = request(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::FolderChecked {
        ticket,
        access: FolderAccess::Available,
    });
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    shell.receive(BackgroundEvent::FolderChecked {
        ticket: next,
        access: FolderAccess::Denied,
    });
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let status = catalogue.text("settings.folder_denied");
    let spoken = crate::translation::german(
        include_str!("../../../languages/de-DE/settings.ftl"),
        "settings-folder_status",
        &[("number", "1"), ("status", status)],
    )
    .ok_or("missing announced status")?;
    harness.get_by_role_and_label(Role::Label, &spoken);
    assert!(
        harness
            .query_by_label_contains(catalogue.text("settings.folder_missing"))
            .is_none()
    );
    assert!(
        harness
            .query_by_label_contains(catalogue.text("settings.folder_available"))
            .is_none()
    );
    Ok(())
}
