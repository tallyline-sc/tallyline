// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder metadata estimates in the drawn desktop shell.

#[path = "folder_preview/access.rs"]
mod access;
#[path = "folder_preview/channel.rs"]
mod channel;
#[path = "folder_preview/cutoff.rs"]
mod cutoff;
#[path = "folder_preview/edit.rs"]
mod edit;
#[path = "folder_preview/filters.rs"]
mod filters;
#[path = "folder_preview/guard.rs"]
mod guard;
#[path = "folder_preview/import.rs"]
mod import;
#[path = "folder_preview/interaction.rs"]
mod interaction;
#[path = "folder_preview/management.rs"]
mod management;
#[path = "folder_preview/retry.rs"]
mod retry;

use crate::Fixture;
use egui::accesskit::{Live, Role};
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, FolderDepth, ImportCutoff,
};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, FolderEstimate, FolderFailure, FolderRequest};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

fn request(harness: &mut Harness<'_, Fixture>) -> Result<FolderRequest, String> {
    let shell = &mut harness.state_mut().shell;
    let request = shell
        .take_folder_preview()
        .ok_or("expected an explicit preview")?;
    assert!(shell.take_folder_preview().is_none());
    Ok(request)
}

fn enter_folder(harness: &mut Harness<'_, Fixture>) {
    enter_path(
        harness,
        if cfg!(windows) {
            r"D:\private-folder"
        } else {
            "/private-folder"
        },
    );
}

fn enter_path(harness: &mut Harness<'_, Fixture>, path: &str) {
    let field = harness.get_by_role_and_label(Role::TextInput, "Screenshot folder");
    field.focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Screenshot folder")
        .type_text(path);
    harness.run();
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
}

#[test]
fn edits_cancel_a_scan_and_late_results_do_not_change_the_new_selection() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0)).unwrap();
    harness.state_mut().shell.show_settings();
    harness.run();
    enter_folder(&mut harness);
    let button = "Preview files";
    harness.get_by_role_and_label(Role::Button, button).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let first = request(&mut harness)?;
    assert_eq!(first.cutoff, None);
    assert_eq!(first.selection.depth(), FolderDepth::Direct);
    assert!(!first.ticket.cancelled());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Cancel preview")
            .is_focused()
    );
    harness
        .get_by_role_and_label(Role::CheckBox, "Include subfolders")
        .click_accesskit();
    harness.run();
    assert!(first.ticket.cancelled());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: first.ticket.clone(),
            result: Err(FolderFailure::Unavailable),
        });
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, button)
        .click_accesskit();
    harness.run();
    let next = request(&mut harness)?;
    assert_eq!(next.selection.depth(), FolderDepth::Recursive);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: first.ticket,
            result: Err(FolderFailure::Unavailable),
        });
    harness.run();
    let pending = harness.get_by_role_and_label(Role::Label, "Counting files…");
    assert_eq!(pending.accesskit_node().live(), Live::Polite);
    harness
        .get_by_role_and_label(Role::Button, "Cancel preview")
        .click_accesskit();
    harness.run();
    assert!(next.ticket.cancelled());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn onboarding_keeps_the_estimate_when_the_language_changes() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0).unwrap();
    harness.state_mut().shell.leave_settings();
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Screenshot folder preview");
    enter_folder(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Preview files")
        .click_accesskit();
    harness.run();
    let query = request(&mut harness)?;
    let counts = ImportCutoff::newer_than(Timestamp::from_seconds(60))
        .preview()
        .observe(CaptureTime::from_resolution(
            None,
            Timestamp::from_seconds(12),
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ));
    let event = BackgroundEvent::FolderPreviewed {
        ticket: query.ticket,
        result: Ok(FolderEstimate {
            counts,
            channel: None,
            links: 1,
            unavailable: 2,
            invalid_times: 3,
            changed: 4,
        }),
    };
    assert!(!format!("{event:?}").contains("private-folder"));
    let shell = &mut harness.state_mut().shell;
    shell.receive(event);
    harness.run();
    let summary = "Estimated files included 0 · Skipped by date 1";
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Label, summary)
            .accesskit_node()
            .live(),
        Live::Polite
    );
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let translated = |id: &str, values: &[(&str, &str)]| {
        crate::translation::german(
            include_str!("../../languages/de-DE/settings.ftl"),
            id,
            values,
        )
        .ok_or_else(|| format!("missing translated expectation {id}"))
    };
    let excluded = translated(
        "settings-folder_counts",
        &[("included", "0"), ("skipped", "1")],
    )?;
    let german = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(german));
    harness.run();
    harness.get_by_role_and_label(Role::Label, &excluded);
    harness.get_by_role_and_label(
        Role::Label,
        &translated(
            "settings-folder_issues",
            &[
                ("links", "1"),
                ("unavailable", "2"),
                ("invalid", "3"),
                ("changed", "4"),
            ],
        )?,
    );
    harness.get_by_role_and_label(
        Role::Label,
        &translated(
            "settings-folder_bound",
            &[("time", "01.01.1970 00:01:00 UTC")],
        )?,
    );
    harness.get_by_role_and_label(
        Role::Label,
        &translated(
            "settings-folder_uncertain",
            &[("time", "01.01.1970 00:00:12 UTC")],
        )?,
    );
    harness
        .get_by_role_and_label(Role::CheckBox, catalogue.text("settings.folder_older"))
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(
        Role::Label,
        &translated(
            "settings-folder_counts",
            &[("included", "1"), ("skipped", "0")],
        )?,
    );
    harness.get_by_role_and_label(Role::Label, catalogue.text("settings.folder_age"));
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    harness
        .get_by_role_and_label(Role::Button, catalogue.text("settings.folder_start"))
        .click_accesskit();
    harness.run();
    let rescan = request(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: rescan.ticket,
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
    harness.get_by_role_and_label(Role::Label, &excluded);
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn invalid_fields_never_reach_the_worker_and_a_failed_delivery_allows_retry() -> Result<(), String>
{
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    let preview = |harness: &mut Harness<'_, Fixture>| {
        harness
            .get_by_role_and_label(Role::Button, "Preview files")
            .click_accesskit();
        harness.run();
    };
    preview(&mut harness);
    harness.get_by_role_and_label(Role::Label, "Enter the full path to a folder.");
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    enter_folder(&mut harness);
    let extension = "File extensions";
    harness
        .get_by_role_and_label(Role::TextInput, extension)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, extension)
        .type_text("JPG, ");
    harness.run();
    preview(&mut harness);
    let help = harness.get_by_role_and_label(
        Role::Label,
        "Remove extra commas or enter an extension in each position.",
    );
    let field = harness.get_by_role_and_label(Role::TextInput, extension);
    assert!(
        field
            .accesskit_node()
            .data()
            .described_by()
            .contains(&help.accesskit_node().locate().0)
    );
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    harness
        .get_by_role_and_label(Role::TextInput, extension)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, extension)
        .type_text("png");
    harness.run();
    preview(&mut harness);
    let scan = request(&mut harness)?;
    assert_eq!(scan.selection.extensions(), ["jpg", "png"]);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: scan.ticket,
            result: Err(FolderFailure::Busy),
        });
    harness.run();
    let notice =
        harness.get_by_role_and_label(Role::Label, "Preview unavailable. Try again shortly.");
    assert_eq!(notice.accesskit_node().live(), Live::Polite);
    preview(&mut harness);
    let retry = request(&mut harness)?;
    drop(harness);
    assert!(retry.ticket.cancelled());
    Ok(())
}

#[test]
fn releasing_cancel_as_the_result_arrives_does_not_start_another_scan() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    enter_folder(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Preview files")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let scan = request(&mut harness)?;
    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel preview");
    let pos = cancel.rect().center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    cancel.hover();
    harness.event(button(true));
    harness.step();
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: scan.ticket,
            result: Err(FolderFailure::Busy),
        });
    harness.event(button(false));
    harness.run();
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    harness.get_by_role_and_label(Role::Label, "Preview unavailable. Try again shortly.");
    Ok(())
}
