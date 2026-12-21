// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session targets remain stable while settings are being saved.

use super::{access, management};
use crate::Fixture;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::UexEnvironment;
use tallyline_ui::api::model::{
    BackgroundEvent, BackgroundFailure, FolderAccess, GameWitnessView, UserAction,
};
use tallyline_workflows::api::model::Theme;

const EDIT: &str = "Game channel for folder 1";
const LIVE_TARGET: &str = "Folder 1 · LIVE → UEX LIVE";

fn assert_locked(harness: &mut Harness<'_, Fixture>) {
    let folders = harness.state().shell.capture_folders().clone();
    let radio = harness
        .get_by_role_and_label(Role::RadioGroup, EDIT)
        .get_by_role_and_label(Role::RadioButton, "PTU");
    assert!(radio.accesskit_node().is_disabled());
    radio.click_accesskit();
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(&folders, harness.state().shell.capture_folders());
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    assert!(harness.state().commands.is_empty());
}

#[test]
fn the_confirmed_target_stays_visible_during_saves_but_edits_wait_for_the_worker()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = management::preview(&mut harness)?;
    harness
        .get_by_role_and_label(Role::RadioButton, "LIVE")
        .click_accesskit();
    harness.run();
    management::add(&mut harness, ticket, folder)?;
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, EDIT)
        .click_accesskit();
    harness.run();
    let id = harness
        .get_by_role_and_label(Role::Label, LIVE_TARGET)
        .accesskit_node()
        .id();
    for action in [
        UserAction::ChooseTheme(Theme::HighContrast),
        UserAction::ChangeEnvironmentMapping(GameEnvironment::Live, UexEnvironment::Ptu),
    ] {
        harness
            .get_by_role_and_label(Role::RadioGroup, EDIT)
            .get_by_role_and_label(Role::RadioButton, "LIVE")
            .focus();
        harness.run();
        assert!(harness.state_mut().shell.act(action).is_some());
        harness.run();
        assert_eq!(
            harness
                .get_by_role_and_label(Role::Label, LIVE_TARGET)
                .accesskit_node()
                .id(),
            id
        );
        assert_locked(&mut harness);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::Failure(BackgroundFailure::SettingsSave));
        harness.run();
        assert_eq!(
            harness
                .get_by_role_and_label(Role::Label, LIVE_TARGET)
                .accesskit_node()
                .id(),
            id
        );
    }
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsStopped(
            BackgroundFailure::StorageUnavailable,
        ));
    harness.run();
    assert_locked(&mut harness);
    Ok(())
}

#[test]
fn revising_the_first_entry_keeps_the_second_target_in_the_tree_during_the_action_frame()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    let path = if cfg!(windows) {
        r"D:\StarCitizen\PTU\screenshots"
    } else {
        "/StarCitizen/PTU/screenshots"
    };
    super::enter_folder(&mut harness);
    let (ticket, folder) = management::preview(&mut harness)?;
    management::add(&mut harness, ticket, folder)?;
    super::enter_path(&mut harness, path);
    let (ticket, second) = management::preview_channel(&mut harness, Some(GameEnvironment::Ptu))?;
    management::add(&mut harness, ticket, second.clone())?;
    harness
        .get_by_role_and_label(Role::DisclosureTriangle, EDIT)
        .click_accesskit();
    harness.run();
    let ids = |harness: &Harness<'_, Fixture>| {
        let group = harness.get_by_role_and_label(Role::Group, "Folder 2");
        let target = group.get_by_role_and_label(Role::Label, "Folder 2 · PTU → UEX PTU");
        (group.accesskit_node().id(), target.accesskit_node().id())
    };
    let before = ids(&harness);
    harness
        .get_by_role_and_label(Role::RadioGroup, EDIT)
        .get_by_role_and_label(Role::RadioButton, "LIVE")
        .click_accesskit();
    harness.step();
    assert_eq!(ids(&harness), before);
    harness.run();
    assert_eq!(ids(&harness), before);
    harness.get_by_role_and_label(Role::Label, LIVE_TARGET);
    assert_eq!(
        harness.state().shell.capture_folders().folders().last(),
        Some(&second)
    );
    harness
        .get_by_role_and_label(Role::Button, "Remove folder 1")
        .click_accesskit();
    harness.run();
    let remaining = harness.get_by_role_and_label(Role::Group, "Folder 1");
    assert_eq!(remaining.accesskit_node().id(), before.0);
    remaining.get_by_role_and_label(Role::Label, "Folder 1 · PTU → UEX PTU");
    assert_eq!(harness.state().shell.capture_folders().folders(), &[second]);
    Ok(())
}

#[test]
fn the_channel_keeps_its_identity_when_the_path_or_an_access_result_appears() -> Result<(), String>
{
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = management::preview(&mut harness)?;
    management::add(&mut harness, ticket, folder)?;

    harness
        .get_by_role_and_label(Role::DisclosureTriangle, EDIT)
        .click_accesskit();
    harness.run();
    let radio_id = |harness: &Harness<'_, Fixture>| {
        harness
            .get_by_role_and_label(Role::RadioGroup, EDIT)
            .get_by_role_and_label(Role::RadioButton, "From path")
            .accesskit_node()
            .id()
    };
    let id = radio_id(&harness);
    harness
        .get_by_role_and_label(Role::Button, "Show path for folder 1")
        .click_accesskit();
    harness.run();
    assert_eq!(radio_id(&harness), id);
    for access in [FolderAccess::Denied, FolderAccess::Available] {
        let ticket = access::request(&mut harness)?;
        harness
            .get_by_role_and_label(Role::RadioGroup, EDIT)
            .get_by_role_and_label(Role::RadioButton, "From path")
            .focus();
        harness.run();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::FolderChecked { ticket, access });
        harness.run();
        assert_eq!(radio_id(&harness), id);
        assert!(
            harness
                .get_by_role_and_label(Role::RadioGroup, EDIT)
                .get_by_role_and_label(Role::RadioButton, "From path")
                .is_focused()
        );
    }
    Ok(())
}

#[test]
fn the_filter_button_keeps_focus_when_a_repeat_access_check_finishes() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    super::enter_folder(&mut harness);
    let (ticket, folder) = management::preview(&mut harness)?;
    management::add(&mut harness, ticket, folder)?;
    let edit = "Edit filters for folder 1";
    for access in [FolderAccess::Denied, FolderAccess::Available] {
        let ticket = access::request(&mut harness)?;
        let button = harness.get_by_role_and_label(Role::Button, edit);
        let id = button.accesskit_node().id();
        button.focus();
        harness.run();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::FolderChecked { ticket, access });
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, edit);
        assert_eq!(button.accesskit_node().id(), id);
        assert!(button.is_focused());
    }
    Ok(())
}
