// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session filter edits through the drawn folder list.

use super::management;
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::slice;
use tallyline_capture::api::model::{FolderDepth, FolderSelection, ImportCutoff, WatchedFolder};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, UserAction};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const EDIT: &str = "Edit filters for folder 1";
const GROUP: &str = "Filters for folder 1";
const APPLY: &str = "Apply filters for folder 1";
const SUCCESS: &str = "Filters applied to folder 1.";
const SECOND_EDIT: &str = "Edit filters for folder 2";
const SECOND_GROUP: &str = "Filters for folder 2";
const EXTENSIONS: &str = "File extensions";
const DATE: &str = "New cutoff (UTC)";
const ANY_AGE: &str = "Include files of any age";

fn add_folder(
    harness: &mut Harness<'_, Fixture>,
    cutoff: ImportCutoff,
) -> Result<WatchedFolder, String> {
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(harness);
    let (ticket, folder) = management::preview_at(harness, None, cutoff)?;
    management::add(harness, ticket, folder.clone())?;
    Ok(folder)
}

fn enter_other_path(harness: &mut Harness<'_, Fixture>) {
    let path = if cfg!(windows) { r"D:\other" } else { "/other" };
    super::enter_path(harness, path);
}

pub(super) fn add_two_folders(
    harness: &mut Harness<'_, Fixture>,
) -> Result<[WatchedFolder; 2], String> {
    let first = add_folder(harness, ImportCutoff::include_older())?;
    enter_other_path(harness);
    let (ticket, second) = management::preview(harness)?;
    management::add(harness, ticket, second.clone())?;
    Ok([first, second])
}

fn click(harness: &mut Harness<'_, Fixture>, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click_accesskit();
    harness.run();
}

pub(super) fn open(harness: &mut Harness<'_, Fixture>) {
    harness.get_by_role_and_label(Role::Button, EDIT).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
}

pub(super) fn enter_extensions(harness: &mut Harness<'_, Fixture>, group: &str, value: &str) {
    let input = harness
        .get_by_role_and_label(Role::Group, group)
        .get_by_role_and_label(Role::TextInput, EXTENSIONS);
    assert!(input.is_focused());
    input.type_text(value);
    harness.run();
}

fn edit_second_folder(harness: &mut Harness<'_, Fixture>) {
    click(harness, Role::Button, SECOND_EDIT);
    enter_extensions(harness, SECOND_GROUP, "bmp");
}

fn assert_single_folder(harness: &Harness<'_, Fixture>, expected: &WatchedFolder) {
    let folders = harness.state().shell.capture_folders().folders();
    assert_eq!(folders, slice::from_ref(expected));
}

fn assert_input_error(harness: &Harness<'_, Fixture>, label: &str, message: &str) {
    let group = harness.get_by_role_and_label(Role::Group, GROUP);
    let input = group.get_by_role_and_label(Role::TextInput, label);
    let error = group.get_by_role_and_label(Role::Label, message);
    assert!(input.is_focused());
    assert_eq!(error.accesskit_node().live(), Live::Polite);
    let node = input.accesskit_node();
    let error_id = error.accesskit_node().locate().0;
    assert!(node.data().described_by().contains(&error_id));
}

#[test]
fn filters_apply_together_without_rounding_the_cutoff_or_enabling_a_folder() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    let cutoff = ImportCutoff::newer_than(Timestamp::from_millis(60_987));
    let folder = add_folder(&mut harness, cutoff)?.disable();
    click(&mut harness, Role::Button, "Disable folder 1");
    open(&mut harness);
    enter_extensions(&mut harness, GROUP, "JPG, png, PNG");
    harness
        .get_by_role_and_label(Role::Group, GROUP)
        .get_by_role_and_label(Role::CheckBox, "Include subfolders")
        .click_accesskit();
    harness.run();
    assert_single_folder(&harness, &folder);

    click(&mut harness, Role::Button, APPLY);
    let selection = FolderSelection::with_extensions(FolderDepth::Recursive, &["jpg", "png"])
        .map_err(|error| error.to_string())?;
    assert_single_folder(&harness, &folder.with_selection(selection));
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_folder_preview().is_none());
    assert!(shell.take_folder_confirmation().is_none());
    assert!(shell.take_folder_check().is_none());
    assert!(harness.state().commands.is_empty());
    let edit = harness.get_by_role_and_label(Role::Button, EDIT);
    assert!(edit.is_focused());
    Ok(())
}

fn clear_cutoff(harness: &mut Harness<'_, Fixture>) {
    open(harness);
    let group = harness.get_by_role_and_label(Role::Group, GROUP);
    let warning = group.get_by_role_and_label(
        Role::Label,
        "You cannot submit observations more than 24 hours old.",
    );
    let warning_id = warning.accesskit_node().locate().0;
    for (role, label) in [(Role::CheckBox, ANY_AGE), (Role::TextInput, DATE)] {
        let control = group.get_by_role_and_label(role, label);
        let node = control.accesskit_node();
        assert!(node.data().described_by().contains(&warning_id));
    }
    group.get_by_role_and_label(Role::CheckBox, ANY_AGE).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, DATE);
    assert!(input.accesskit_node().is_disabled());
    click(harness, Role::Button, APPLY);
}

fn repeat_apply(harness: &mut Harness<'_, Fixture>) {
    let notice = harness.get_by_role_and_label(Role::Label, SUCCESS);
    assert_eq!(notice.accesskit_node().live(), Live::Polite);
    let id = notice.accesskit_node().id();
    harness.step();
    let unchanged = harness.get_by_role_and_label(Role::Label, SUCCESS);
    assert_eq!(unchanged.accesskit_node().id(), id);

    open(harness);
    let success = harness.query_by_role_and_label(Role::Label, SUCCESS);
    assert!(success.is_none());
    click(harness, Role::Button, APPLY);
    let repeated = harness.get_by_role_and_label(Role::Label, SUCCESS);
    assert_eq!(repeated.accesskit_node().live(), Live::Polite);
}

fn apply_in_german(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    let source = include_str!("../../../languages/de-DE/settings.ftl");
    let date = crate::translation::german(source, "settings-folder_edit_date", &[])
        .ok_or("missing cutoff label")?;
    let args = [("number", "1")];
    let apply = crate::translation::german(source, "settings-folder_apply_filters", &args)
        .ok_or("missing apply button")?;
    let settings = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, &date);
    assert!(input.is_focused());
    harness.get_by_role_and_label(Role::Button, &apply).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    Ok(())
}

#[test]
fn the_cutoff_can_be_cleared_then_set_again_in_german_while_another_preview_is_pending()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    let cutoff = ImportCutoff::newer_than(Timestamp::from_seconds(60));
    let folder = add_folder(&mut harness, cutoff)?;
    enter_other_path(&mut harness);
    click(&mut harness, Role::Button, "Preview files");
    let pending = super::request(&mut harness)?;

    clear_cutoff(&mut harness);
    let all = folder.with_cutoff(ImportCutoff::include_older());
    assert_single_folder(&harness, &all);
    repeat_apply(&mut harness);
    open(&mut harness);
    click(&mut harness, Role::CheckBox, ANY_AGE);
    click(&mut harness, Role::Button, APPLY);
    assert_single_folder(&harness, &all);
    let success = harness.query_by_role_and_label(Role::Label, SUCCESS);
    assert!(success.is_none());
    assert_input_error(
        &harness,
        DATE,
        "Enter a valid UTC date and time, e.g. 2026-01-31 14:30:00.",
    );
    harness
        .get_by_role_and_label(Role::TextInput, DATE)
        .type_text("01.01.1970 00:00:59");
    harness.run();
    apply_in_german(&mut harness)?;
    let earlier = ImportCutoff::newer_than(Timestamp::from_seconds(59));
    assert_single_folder(&harness, &all.with_cutoff(earlier));
    assert!(!pending.ticket.cancelled());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn escape_cancels_only_the_focused_editor_and_removal_discards_its_draft() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    let original = add_two_folders(&mut harness)?;
    open(&mut harness);
    enter_extensions(&mut harness, GROUP, ".bad");
    click(&mut harness, Role::Button, APPLY);
    assert_input_error(
        &harness,
        EXTENSIONS,
        "Enter extensions without dots or slashes, e.g. png, jpg.",
    );
    edit_second_folder(&mut harness);
    harness.key_press(Key::Escape);
    harness.run();
    let edit = harness.get_by_role_and_label(Role::Button, SECOND_EDIT);
    assert!(edit.is_focused());
    harness.get_by_role_and_label(Role::Group, GROUP);
    assert_eq!(harness.state().shell.capture_folders().folders(), &original);

    click(&mut harness, Role::Button, "Remove folder 1");
    super::enter_folder(&mut harness);
    let [first, second] = original;
    let (ticket, restored) = management::preview_at(&mut harness, None, first.cutoff())?;
    management::add(&mut harness, ticket, restored)?;
    click(&mut harness, Role::Button, SECOND_EDIT);
    let input = harness
        .get_by_role_and_label(Role::Group, SECOND_GROUP)
        .get_by_role_and_label(Role::TextInput, EXTENSIONS);
    assert!(input.is_focused());
    let node = input.accesskit_node();
    assert!(node.value().as_deref().is_none_or(str::is_empty));
    click(&mut harness, Role::Button, "Apply filters for folder 2");
    let draft = harness.query_by_role_and_label(Role::Group, SECOND_GROUP);
    assert!(draft.is_none());
    let folders = harness.state().shell.capture_folders().folders();
    assert_eq!(folders, &[second, first]);
    Ok(())
}

#[test]
fn drafts_follow_the_folder_after_renumbering_and_wait_for_a_settings_save() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    let [_, second] = add_two_folders(&mut harness)?;
    edit_second_folder(&mut harness);
    click(&mut harness, Role::Button, "Remove folder 1");
    click(&mut harness, Role::Button, "Disable folder 1");
    let disabled = second.disable();
    assert!(
        harness
            .state_mut()
            .shell
            .act(UserAction::ChooseTheme(Theme::HighContrast))
            .is_some()
    );
    harness.run();
    let apply = harness.get_by_role_and_label(Role::Button, APPLY);
    assert!(apply.accesskit_node().is_disabled());
    apply.click_accesskit();
    harness.run();
    assert_single_folder(&harness, &disabled);

    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::Failure(BackgroundFailure::SettingsSave));
    harness.run();
    click(&mut harness, Role::Button, APPLY);
    let selection = FolderSelection::with_extensions(FolderDepth::Direct, &["bmp"])
        .map_err(|error| error.to_string())?;
    let revised = disabled.with_selection(selection);
    open(&mut harness);
    click(&mut harness, Role::CheckBox, ANY_AGE);
    let cancel = "Cancel filter changes for folder 1";
    click(&mut harness, Role::Button, cancel);
    let edit = harness.get_by_role_and_label(Role::Button, EDIT);
    assert!(edit.is_focused());
    open(&mut harness);
    click(&mut harness, Role::Button, APPLY);
    assert_single_folder(&harness, &revised);
    Ok(())
}
