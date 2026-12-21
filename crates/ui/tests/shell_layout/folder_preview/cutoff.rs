// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The preview preserves an explicit UTC second through changes to display preferences.

use super::{enter_folder, request};
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, ImportCutoff, WatchedFolder,
};
use tallyline_shared_kernel::api::model::FolderLocation;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, FolderEstimate};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

fn edit(harness: &mut Harness<'_, Fixture>, label: &str, value: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .type_text(value);
    harness.run();
}

#[test]
fn the_utc_second_survives_a_language_switch_before_the_scan() -> Result<(), String> {
    let german = Catalogue::german().map_err(|error| error.to_string())?;
    for spelling in ["2024-02-29 12:34:56", "29.02.2024 12:34:56"] {
        let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
        harness.state_mut().shell.show_settings();
        harness.run();
        enter_folder(&mut harness);
        edit(&mut harness, "Only files newer than (UTC)", spelling);
        let settings = AppSettings::default().with_ui_language(UiLanguage::German);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(settings));
        harness.run();
        let label = german.text("settings.folder_cutoff");
        assert!(
            harness
                .get_by_role_and_label(Role::TextInput, label)
                .is_focused()
        );
        harness.get_by_role_and_label(Role::Label, german.text("settings.folder_age"));
        harness
            .get_by_role_and_label(Role::Button, german.text("settings.folder_start"))
            .click_accesskit();
        harness.run();
        let scan = request(&mut harness)?;
        assert_eq!(scan.cutoff, Some(Timestamp::from_seconds(1_709_210_096)));
        edit(&mut harness, label, "0");
        assert!(scan.ticket.cancelled());
        assert!(harness.state_mut().shell.take_folder_preview().is_none());
        assert!(harness.state().commands.is_empty());
    }
    Ok(())
}

#[test]
fn older_files_share_the_cutoff_warning_and_hide_the_inactive_bound() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    enter_folder(&mut harness);
    let label = "Only files newer than (UTC)";
    edit(&mut harness, label, "1970-01-01 00:01:00");
    harness
        .get_by_role_and_label(Role::Button, "Preview files")
        .click_accesskit();
    harness.run();
    let scan = request(&mut harness)?;
    let limit = scan.cutoff.ok_or("expected an explicit cutoff")?;
    let location =
        FolderLocation::from_resolved(scan.directory.clone().into(), scan.directory.into())
            .ok_or("expected a directory")?;
    let folder = WatchedFolder::at_cutoff(location, ImportCutoff::newer_than(limit))
        .with_selection(scan.selection);
    let counts = ImportCutoff::newer_than(limit)
        .preview()
        .observe(CaptureTime::from_resolution(
            None,
            limit,
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: scan.ticket,
            result: Ok(FolderEstimate {
                counts,
                channel: None,
                links: 0,
                unavailable: 0,
                invalid_times: 0,
                changed: 0,
            }),
        });
    harness.run();
    let warning = "You cannot submit observations more than 24 hours old.";
    let age = harness.get_by_role_and_label(Role::Label, warning);
    let toggle = "Include older files in the estimate";
    for (role, text) in [(Role::TextInput, label), (Role::CheckBox, toggle)] {
        let control = harness.get_by_role_and_label(role, text);
        assert!(
            control
                .accesskit_node()
                .data()
                .described_by()
                .contains(&age.accesskit_node().locate().0)
        );
    }
    let bound = "Cutoff 1970-01-01 00:01:00 UTC";
    harness.get_by_role_and_label(Role::Label, bound);
    harness
        .get_by_role_and_label(Role::CheckBox, toggle)
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::CheckBox, toggle)
            .is_focused()
    );
    harness.get_by_role_and_label(Role::Label, warning);
    let note = harness.get_by_role_and_label(
        Role::Label,
        "This session will use your file filters and game channel choice for all capture times.",
    );
    let add = harness.get_by_role_and_label(Role::Button, "Add folder for this session");
    assert!(
        add.accesskit_node()
            .data()
            .described_by()
            .contains(&note.accesskit_node().locate().0)
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Label, bound)
            .is_none()
    );
    harness.get_by_role_and_label(
        Role::Label,
        "Estimated files included 1 · Skipped by date 0",
    );
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_role_and_label(Role::Label, bound);
    harness.get_by_role_and_label(
        Role::Label,
        "Estimated files included 0 · Skipped by date 1",
    );
    assert!(
        harness
            .get_by_role_and_label(Role::CheckBox, toggle)
            .is_focused()
    );
    harness.get_by_role_and_label(
        Role::Label,
        "This session will use your file filters, game channel choice and preview cutoff.",
    );
    harness.key_press(Key::Space);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Add folder for this session")
        .click_accesskit();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let ticket = shell
        .take_folder_confirmation()
        .ok_or("expected a recheck")?;
    shell.receive(BackgroundEvent::FolderConfirmed {
        ticket,
        result: Ok(folder.clone()),
    });
    assert_eq!(
        shell.capture_folders().folders(),
        &[folder.with_cutoff(ImportCutoff::include_older())]
    );
    assert!(shell.take_folder_preview().is_none());
    Ok(())
}

#[test]
fn an_invalid_utc_edit_explains_the_error_on_the_field_and_never_queues_a_scan()
-> Result<(), String> {
    for invalid in [
        "2023-02-29 12:00:00",
        "31.04.2026 10:11:12",
        "1969-12-31 23:59:59",
        "2026-01-01 24:00:00",
        "2026-01-01 12:00:60",
        "01/02/2026 03:04:05",
        "2026-01-01 00:00:000",
        "2026-01-01 +1:00:00",
    ] {
        let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
        harness.state_mut().shell.show_settings();
        harness.run();
        enter_folder(&mut harness);
        let label = "Only files newer than (UTC)";
        edit(&mut harness, label, invalid);
        harness
            .get_by_role_and_label(Role::Button, "Preview files")
            .click_accesskit();
        harness.run();
        assert!(
            harness.state_mut().shell.take_folder_preview().is_none(),
            "{invalid}"
        );
        let error = harness.get_by_role_and_label(
            Role::Label,
            "Enter a valid UTC date and time, e.g. 2026-01-31 14:30:00.",
        );
        assert_eq!(error.accesskit_node().live(), Live::Polite);
        let input = harness.get_by_role_and_label(Role::TextInput, label);
        assert!(
            input
                .accesskit_node()
                .data()
                .described_by()
                .contains(&error.accesskit_node().locate().0)
        );
    }
    Ok(())
}
