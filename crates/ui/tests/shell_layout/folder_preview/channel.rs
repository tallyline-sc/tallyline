// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Temporary channel choices for the drawn folder preview.

use super::{enter_folder, request};
use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::ImportCutoff;
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::model::UexEnvironment;
use tallyline_ui::api::model::{BackgroundEvent, FolderEstimate, GameWitnessView};
use tallyline_workflows::api::model::Theme;

fn finish_preview(
    harness: &mut Harness<'_, Fixture>,
    channel: Option<GameEnvironment>,
) -> Result<(), String> {
    harness
        .get_by_role_and_label(Role::Button, "Preview files")
        .click_accesskit();
    harness.run();
    let query = request(harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderPreviewed {
            ticket: query.ticket,
            result: Ok(FolderEstimate {
                counts: ImportCutoff::include_older().preview(),
                channel,
                links: 0,
                unavailable: 0,
                invalid_times: 0,
                changed: 0,
            }),
        });
    harness.run();
    Ok(())
}

#[test]
fn the_folder_target_follows_the_loaded_mapping_without_a_save_or_rescan() -> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness.state_mut().shell.show_settings();
    harness.run();
    enter_folder(&mut harness);
    finish_preview(&mut harness, Some(GameEnvironment::Eptu))?;
    harness.get_by_role_and_label(Role::Label, "Game channel from path · EPTU");
    harness.get_by_role_and_label(Role::Label, "UEX mapping unavailable.");
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    let target = "Preview · EPTU → UEX LIVE";
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Label, target)
            .accesskit_node()
            .live(),
        Live::Polite
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Preview · EPTU → UEX PTU");
    assert!(
        harness
            .query_by_role_and_label(Role::Label, target)
            .is_none()
    );
    assert!(harness.state_mut().shell.take_folder_preview().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_folder_channel_can_be_tried_by_keyboard_without_changing_the_path_evidence()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.leave_settings();
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    harness.run();
    enter_folder(&mut harness);
    finish_preview(&mut harness, None)?;
    let pending = "Choose a game channel for each image in the queue.";
    harness.get_by_role_and_label(Role::Label, pending);
    let options = harness.get_by_role_and_label(Role::RadioGroup, "Game channel for this preview");
    assert_eq!(
        options
            .get_by_role_and_label(Role::RadioButton, "From path")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );
    for (name, expected) in [
        ("LIVE", "Preview · LIVE → UEX LIVE"),
        ("HOTFIX", "Preview · HOTFIX → UEX LIVE"),
        ("PTU", "Preview · PTU → UEX PTU"),
        ("EPTU", "Preview · EPTU → UEX PTU"),
        ("TECH-PREVIEW", "Preview · TECH-PREVIEW → UEX PTU"),
        ("Ask for each image", pending),
    ] {
        harness
            .get_by_role_and_label(Role::RadioButton, name)
            .focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();
        let choice = harness.get_by_role_and_label(Role::RadioButton, name);
        assert!(choice.is_focused());
        assert_eq!(choice.accesskit_node().toggled(), Some(Toggled::True));
        harness.get_by_role_and_label(Role::Label, expected);
        harness.get_by_role_and_label(Role::Label, "No game channel recognised in the path.");
        assert!(harness.state_mut().shell.take_folder_preview().is_none());
    }
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn changing_the_directory_resets_the_channel_but_changing_a_filter_keeps_it() -> Result<(), String>
{
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.show_settings();
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    harness.run();
    enter_folder(&mut harness);
    finish_preview(&mut harness, Some(GameEnvironment::Ptu))?;
    harness
        .get_by_role_and_label(Role::RadioButton, "Ask for each image")
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(
        Role::Label,
        "Choose a game channel for each image in the queue.",
    );
    harness
        .get_by_role_and_label(Role::RadioButton, "HOTFIX")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "Include subfolders")
        .click_accesskit();
    harness.run();
    finish_preview(&mut harness, Some(GameEnvironment::Ptu))?;
    harness.get_by_role_and_label(Role::Label, "Game channel from path · PTU");
    let fixed = "Preview · HOTFIX → UEX LIVE";
    harness.get_by_role_and_label(Role::Label, fixed);
    harness
        .get_by_role_and_label(Role::TextInput, "Screenshot folder")
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Screenshot folder")
        .type_text("-other");
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Label, fixed)
            .is_none()
    );
    finish_preview(&mut harness, Some(GameEnvironment::TechPreview))?;
    harness.get_by_role_and_label(Role::Label, "Preview · TECH-PREVIEW → UEX PTU");
    assert!(harness.state().commands.is_empty());
    Ok(())
}
