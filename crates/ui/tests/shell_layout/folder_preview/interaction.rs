// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard, language and focus visibility across filter edits.

use super::{filters, management};
use crate::Fixture;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    EnvironmentChoice, FolderDepth, FolderSelection, ImportCutoff,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::Theme;
use tallyline_workflows::api::model::{AppSettings, UiLanguage};

fn press(harness: &mut Harness<'_, Fixture>, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn assert_visible(harness: &Harness<'_, Fixture>, role: Role, text: &str) {
    let control = harness
        .get_by_role_and_label(Role::Group, "Folder 1")
        .get_by_role_and_label(role, text);
    assert!(control.is_focused(), "{text}");
    let viewport = harness.ctx.input(|input| input.content_rect());
    assert!(
        viewport.contains_rect(control.rect()),
        "{text} at {:?}, visible {viewport:?}",
        control.rect()
    );
    if role == Role::TextInput {
        assert!(
            crate::input_frame_paint::visible(harness, control.rect()),
            "{text}"
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__folder_filter_focus_is_visible_at_double_scale()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    filters::add_two_folders(&mut harness)?;
    filters::open(&mut harness);
    assert_visible(&harness, Role::TextInput, "File extensions");
    filters::enter_extensions(&mut harness, "Filters for folder 1", ".bad");
    press(&mut harness, Key::Tab);
    assert_visible(&harness, Role::CheckBox, "Include subfolders");
    press(&mut harness, Key::Tab);
    assert_visible(&harness, Role::CheckBox, "Include files of any age");
    press(&mut harness, Key::Space);
    press(&mut harness, Key::Tab);
    assert_visible(&harness, Role::TextInput, "New cutoff (UTC)");
    press(&mut harness, Key::Tab);
    let apply = "Apply filters for folder 1";
    assert_visible(&harness, Role::Button, apply);
    let id = harness
        .get_by_role_and_label(Role::Button, apply)
        .accesskit_node()
        .id();
    press(&mut harness, Key::Enter);
    assert_visible(&harness, Role::TextInput, "File extensions");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, apply)
            .accesskit_node()
            .id(),
        id
    );
    harness.get_by_role_and_label(Role::Button, apply).focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_visible(&harness, Role::TextInput, "New cutoff (UTC)");
    press(&mut harness, Key::Escape);
    assert_visible(&harness, Role::Button, "Edit filters for folder 1");
    Ok(())
}

fn german(key: &str, values: &[(&str, &str)]) -> Result<String, String> {
    crate::translation::german(
        include_str!("../../../languages/de-DE/settings.ftl"),
        key,
        values,
    )
    .ok_or_else(|| format!("missing translated expectation {key}"))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_cap_1_q_filters__editing_across_views_keeps_the_current_channel_and_exact_cutoff()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.leave_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let cutoff = ImportCutoff::newer_than(Timestamp::from_millis(60_987));
    let (ticket, folder) = management::preview_at(&mut harness, None, cutoff)?;
    management::add(&mut harness, ticket, folder.clone())?;
    harness.get_by_role_and_label(Role::Label, "Cutoff 1970-01-01 00:01:00.987 UTC");
    filters::open(&mut harness);
    filters::enter_extensions(&mut harness, "Filters for folder 1", "png");
    harness.state_mut().shell.show_settings();
    harness.run();
    let channel = "Game channel for folder 1";
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, channel)
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioGroup, channel)
        .get_by_role_and_label(Role::RadioButton, "HOTFIX")
        .click_accesskit();
    harness.run();
    let settings = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    harness.run();
    let bound = german(
        "settings-folder_bound",
        &[("time", "01.01.1970 00:01:00,987 UTC")],
    )?;
    harness.get_by_role_and_label(Role::Label, &bound);
    let apply = german("settings-folder_apply_filters", &[("number", "1")])?;
    harness.get_by_role_and_label(Role::Button, &apply).focus();
    harness.run();
    press(&mut harness, Key::Enter);
    let expected = folder
        .with_environment(EnvironmentChoice::Fixed(GameEnvironment::Hotfix))
        .with_selection(FolderSelection::with_extensions(FolderDepth::Direct, &["png"]).unwrap());
    assert_eq!(
        harness.state().shell.capture_folders().folders(),
        &[expected]
    );
    Ok(())
}

#[test]
fn extension_guidance_stays_attached_until_the_extension_list_changes() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    filters::add_two_folders(&mut harness)?;
    filters::open(&mut harness);
    filters::enter_extensions(&mut harness, "Filters for folder 1", "png,");
    let apply = "Apply filters for folder 1";
    harness
        .get_by_role_and_label(Role::Button, apply)
        .click_accesskit();
    harness.run();
    let empty = "Remove extra commas or enter an extension in each position.";
    harness.get_by_role_and_label(Role::Label, empty);
    press(&mut harness, Key::Tab);
    press(&mut harness, Key::Space);
    harness.get_by_role_and_label(Role::Label, empty);
    let input = harness
        .get_by_role_and_label(Role::Group, "Filters for folder 1")
        .get_by_role_and_label(Role::TextInput, "File extensions");
    input.set_text_value_accesskit(&"a".repeat(257));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Label, empty)
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, apply)
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(
        Role::Label,
        "Limit the extension list to 256 characters, including commas and spaces.",
    );
    let settings = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    harness.run();
    let args = [("number", "1")];
    let title = german("settings-folder_filters", &args)?;
    let extensions = german("settings-folder_types", &[])?;
    let limit = german("settings-folder_list_length", &[])?;
    let group = harness.get_by_role_and_label(Role::Group, &title);
    let types = group.get_by_role_and_label(Role::TextInput, &extensions);
    assert!(types.is_focused());
    let message = group.get_by_role_and_label(Role::Label, &limit);
    assert!(
        types
            .accesskit_node()
            .data()
            .described_by()
            .contains(&message.accesskit_node().locate().0)
    );
    group.get_by_role_and_label(Role::CheckBox, &german("settings-folder_recursive", &[])?);
    group.get_by_role_and_label(Role::CheckBox, &german("settings-folder_any_age", &[])?);
    group
        .get_by_role_and_label(
            Role::Button,
            &german("settings-folder_cancel_filters", &args)?,
        )
        .focus();
    harness.run();
    press(&mut harness, Key::Space);
    let edit = german("settings-folder_edit_filters", &args)?;
    assert!(
        harness
            .get_by_role_and_label(Role::Button, &edit)
            .is_focused()
    );
    Ok(())
}
