// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual import from the confirmed session list.

use super::filters;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::model::UexEnvironment;
use tallyline_ui::api::model::{
    BackgroundEvent, GameWitnessView, ImportSelection, ImportState, ImportSummary,
};
use tallyline_workflows::api::model::Theme;

const ALL: &str = "Import from all active folders";

#[test]
fn releasing_cancel_as_a_scan_finishes_never_queues_a_new_import() -> Result<(), String> {
    use egui::{Event, Modifiers, PointerButton};

    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    filters::add_two_folders(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(BackgroundEvent::FolderImportAvailable);
    harness.run();
    harness.get_by_role_and_label(Role::Button, ALL).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let _request = harness
        .state_mut()
        .shell
        .take_folder_import()
        .ok_or("missing request")?;
    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel folder import");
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
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderImportRefused);
    harness.event(button(false));
    harness.run();
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    Ok(())
}

#[test]
fn confirmation_alone_never_imports_and_only_the_selected_folder_can_cancel() -> Result<(), String>
{
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    filters::add_two_folders(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderImportAvailable);
    harness.run();
    let action = "Import from folder 2";
    harness.get_by_role_and_label(Role::Button, action).focus();
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, action);
    assert!(button.is_focused());
    assert!(
        harness
            .ctx
            .input(|input| input.content_rect())
            .contains_rect(button.rect())
    );
    harness.key_press(Key::Space);
    harness.run();
    let status = harness.get_by_label("Importing from folder 2…");
    assert_eq!(status.accesskit_node().live(), Live::Polite);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Cancel import from folder 2")
            .is_focused()
    );
    let request = harness
        .state_mut()
        .shell
        .take_folder_import()
        .ok_or("missing import request")?;
    let ImportSelection::One(folder) = request.selection else {
        return Err("wrong scan scope".into());
    };
    assert_eq!(
        harness.state().shell.capture_folders().folders().get(1),
        Some(&folder)
    );
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    for name in [
        ALL,
        "Import from folder 1",
        "Remove folder 2",
        "Disable folder 1",
    ] {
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
    harness.get_by_label("Stopping import. Images already imported will stay in the queue.");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(ImportSummary {
            state: ImportState::Cancelled,
            imported: 2,
            skipped: 3,
            older: 7,
            issues: Default::default(),
        }));
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, action)
            .is_focused()
    );
    harness.get_by_label("Import cancelled. Images already imported are kept. Imported 2 · Skipped 3 · Outside the time filter 7 · Affected entries 0");
    Ok(())
}

#[test]
fn the_global_action_requires_active_folders_and_a_mapping_and_recovers_from_refusal()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    let [first, _] = filters::add_two_folders(&mut harness)?;
    assert!(harness.query_by_label(ALL).is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderImportAvailable);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, ALL)
            .accesskit_node()
            .is_disabled()
    );
    let mut witness = GameWitnessView::default();
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    witness.settings.environment_mapping = mapping.clone();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    harness
        .get_by_role_and_label(Role::Button, "Disable folder 2")
        .click_accesskit();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Import from folder 2")
            .accesskit_node()
            .is_disabled()
    );
    harness
        .get_by_role_and_label(Role::Button, ALL)
        .click_accesskit();
    harness.run();
    let request = harness
        .state_mut()
        .shell
        .take_folder_import()
        .ok_or("missing global request")?;
    let ImportSelection::All(folders) = request.selection else {
        return Err("wrong scan scope".into());
    };
    assert_eq!(request.mapping, mapping);
    assert!(folders.active().eq([&first]));
    assert_eq!(folders.folders().len(), 2);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderImportRefused);
    harness.run();
    harness.get_by_label("Import could not start. Check the settings and try again.");
    harness
        .get_by_role_and_label(Role::Button, "Disable folder 1")
        .click_accesskit();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, ALL)
            .accesskit_node()
            .is_disabled()
    );
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    Ok(())
}

#[test]
fn language_changes_preserve_the_scan_and_worker_shutdown_cancels_it() -> Result<(), String> {
    use tallyline_ui::api::Catalogue;
    use tallyline_ui::api::model::BackgroundFailure;
    use tallyline_workflows::api::model::{AppSettings, UiLanguage};

    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
    filters::add_two_folders(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(BackgroundEvent::FolderImportAvailable);
    harness.run();
    harness.get_by_role_and_label(Role::Button, ALL).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_folder_import().ok_or("missing global request")?;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    harness.run();
    let catalogue = Catalogue::german().map_err(|error| error.to_string())?;
    let cancel = catalogue.text("settings.folder_cancel_all");
    let button = harness.get_by_role_and_label(Role::Button, cancel);
    assert!(button.is_focused());
    assert!(
        harness
            .ctx
            .input(|input| input.content_rect())
            .contains_rect(button.rect())
    );
    assert!(!request.ticket.cancelled());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsStopped(
            BackgroundFailure::StorageUnavailable,
        ));
    harness.run();
    assert!(request.ticket.cancelled());
    assert!(harness.query_by_label(cancel).is_none());
    assert!(harness.state_mut().shell.take_folder_import().is_none());
    Ok(())
}
