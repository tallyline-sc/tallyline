// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes to the game channel of a confirmed folder.

use super::management;
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::EnvironmentChoice;
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::model::UexEnvironment;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const EDIT: &str = "Game channel for folder 1";

fn choose(harness: &mut Harness<'_, Fixture>, label: &str) {
    harness
        .get_by_role_and_label(Role::RadioGroup, EDIT)
        .get_by_role_and_label(Role::RadioButton, label)
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let button = harness
        .get_by_role_and_label(Role::RadioGroup, EDIT)
        .get_by_role_and_label(Role::RadioButton, label);
    assert!(button.is_focused());
    assert_eq!(button.accesskit_node().toggled(), Some(Toggled::True));
}

#[test]
fn the_keyboard_can_revise_a_disabled_folder_without_accessing_it_or_writing_settings()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    harness
        .get_by_role_and_label(Role::CheckBox, "Include subfolders")
        .click_accesskit();
    harness.run();
    let (ticket, folder) = management::preview(&mut harness)?;
    management::add(&mut harness, ticket, folder.clone())?;
    harness
        .get_by_role_and_label(Role::Button, "Disable folder 1")
        .click_accesskit();
    harness.run();
    let edit = harness.get_by_role_and_label(Role::DisclosureTriangle, EDIT);
    assert_eq!(edit.accesskit_node().data().is_expanded(), Some(false));
    edit.focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let edit = harness.get_by_role_and_label(Role::DisclosureTriangle, EDIT);
    assert_eq!(edit.accesskit_node().data().is_expanded(), Some(true));
    for (label, rule) in [
        ("HOTFIX", EnvironmentChoice::Fixed(GameEnvironment::Hotfix)),
        ("Ask for each image", EnvironmentChoice::AskEveryImage),
        ("From path", EnvironmentChoice::Automatic),
    ] {
        choose(&mut harness, label);
        let shell = &mut harness.state_mut().shell;
        assert_eq!(
            shell.capture_folders().folders(),
            &[folder.clone().disable().with_environment(rule)]
        );
        assert!(shell.take_folder_preview().is_none());
        assert!(shell.take_folder_confirmation().is_none());
        assert!(shell.take_folder_check().is_none());
        assert!(harness.state().commands.is_empty());
    }
    Ok(())
}

#[test]
fn switching_back_to_automatic_restores_only_that_folders_channel_with_the_current_mapping()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    let path = if cfg!(windows) {
        r"D:\StarCitizen\EPTU\screenshots"
    } else {
        "/StarCitizen/EPTU/screenshots"
    };
    super::enter_path(&mut harness, path);
    let (ticket, folder) = management::preview_channel(&mut harness, Some(GameEnvironment::Eptu))?;
    harness
        .get_by_role_and_label(Role::RadioButton, "HOTFIX")
        .click_accesskit();
    harness.run();
    management::add(&mut harness, ticket, folder.clone())?;
    harness.get_by_role_and_label(Role::Label, "Folder 1 · UEX mapping unavailable.");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    let bound = harness.get_by_role_and_label(Role::Label, "Folder 1 · HOTFIX → UEX LIVE");
    let id = bound.accesskit_node().id();
    assert_eq!(bound.accesskit_node().live(), Live::Polite);
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, EDIT)
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Game channel from path · EPTU");
    choose(&mut harness, "Ask for each image");
    harness.get_by_role_and_label(
        Role::Label,
        "Folder 1 · Choose a game channel for each image in the queue.",
    );
    choose(&mut harness, "From path");
    let target = harness.get_by_role_and_label(Role::Label, "Folder 1 · EPTU → UEX PTU");
    assert_eq!(target.accesskit_node().id(), id);
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Folder 1 · EPTU → UEX LIVE");
    assert_eq!(harness.state().shell.capture_folders().folders(), &[folder]);
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_open_channel_group_keeps_its_focus_across_localisation_and_wraps_with_the_arrow_keys()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.state_mut().shell.leave_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = management::preview(&mut harness)?;
    management::add(&mut harness, ticket, folder)?;
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, EDIT)
        .click_accesskit();
    harness.run();
    choose(&mut harness, "From path");
    let id = harness
        .get_by_role_and_label(Role::RadioGroup, EDIT)
        .accesskit_node()
        .id();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let german = Catalogue::german().map_err(|error| error.to_string())?;
    let title = crate::translation::german(
        include_str!("../../../languages/de-DE/settings.ftl"),
        "settings-folder_edit_channel",
        &[("number", "1")],
    )
    .ok_or("missing group title")?;
    let group = harness.get_by_role_and_label(Role::RadioGroup, &title);
    assert_eq!(group.accesskit_node().id(), id);
    let path = german.text("settings.folder_automatic");
    assert!(
        group
            .get_by_role_and_label(Role::RadioButton, path)
            .is_focused()
    );
    for (key, label) in [
        (Key::ArrowLeft, german.text("settings.folder_ask")),
        (Key::ArrowRight, path),
        (Key::ArrowDown, "LIVE"),
        (Key::ArrowUp, path),
    ] {
        harness.key_press(key);
        harness.run();
        let radio = harness
            .get_by_role_and_label(Role::RadioGroup, &title)
            .get_by_role_and_label(Role::RadioButton, label);
        assert!(radio.is_focused(), "focus after {key:?}");
        assert_eq!(radio.accesskit_node().toggled(), Some(Toggled::True));
    }
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, &title)
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, &title)
            .is_none()
    );
    assert!(
        harness
            .get_by_role_and_label(Role::DisclosureTriangle, &title)
            .is_focused()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}
