// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local diagnostic previews opened by keyboard without changing account state.

use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, CredentialCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};
use tallyline_workflows::api::{
    DiagnosticExportApplication, DiagnosticInput, DiagnosticPrivacy, DiagnosticSection,
};

fn initialised() -> BackgroundEvent {
    BackgroundEvent::CredentialsUpdated {
        account: tallyline_submission::api::model::AccountState::Unconfigured,
        failure: None,
        available_token: false,
        fallback_available: false,
    }
}

#[test]
fn preview_waits_for_the_session_and_rejects_a_reply_after_an_account_change() {
    let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
    harness.run();
    harness.get_by_label("Help").click();
    harness.run();
    harness.get_by_label("Diagnostics").click();
    harness.run();
    let action = "Preview local diagnostics";
    assert!(harness.get_by_label(action).accesskit_node().is_disabled());
    harness.state_mut().shell.receive(initialised());
    harness.run();
    harness.get_by_label(action).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert!(matches!(
        harness.state_mut().shell.credentials_mut().take_command(),
        Some(CredentialCommand::PreviewDiagnostics(_))
    ));
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        harness
            .state_mut()
            .shell
            .credentials_mut()
            .take_command()
            .is_none()
    );
    harness.state_mut().shell.receive(initialised());
    let outdated = DiagnosticExportApplication::prepare(
        vec![DiagnosticInput::new(DiagnosticSection::Build, "version=9.8.7").unwrap()],
        &DiagnosticPrivacy::new(&[], &[]).unwrap(),
    )
    .unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::DiagnosticsPrepared(Ok(outdated)));
    harness.run();
    assert!(harness.query_by_label("build.txt").is_none());
    harness.get_by_label(action).click();
    harness.run();
    assert!(matches!(
        harness.state_mut().shell.credentials_mut().take_command(),
        Some(CredentialCommand::PreviewDiagnostics(_))
    ));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::DiagnosticsPrepared(Err(
            tallyline_workflows::api::DiagnosticExportFailure::InvalidPrivacy,
        )));
    harness.run();
    let message = Catalogue::english().unwrap();
    let label = message.text("menu.preview_failed");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Label, label)
            .accesskit_node()
            .live(),
        Live::Polite
    );
    assert!(harness.query_by_label("settings.txt").is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_6_r_ui_17a_q_tree__help_opens_local_preview_only_on_request_in_both_languages() {
    for language in [UiLanguage::English, UiLanguage::German] {
        let catalogue = Catalogue::english().unwrap().for_language(language);
        let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
        let settings = AppSettings::from_persisted(Theme::Dark, true).with_ui_language(language);
        open_preview(&mut harness, &catalogue, settings).unwrap();
        let trigger = catalogue.text("menu.preview");
        for file in ["build.txt", "settings.txt"] {
            let node = harness
                .get_by_role_and_label(Role::Document, file)
                .accesskit_node();
            assert_eq!(node.live(), Live::Off);
        }
        assert!(harness.query_by_label("version=0.0.0").is_none());
        assert!(harness.query_by_label("theme=dark").is_none());
        assert!(
            harness
                .query_by_label(catalogue.text("menu.attachment_warning"))
                .is_some()
        );
        assert!(
            harness
                .get_by_role_and_label(Role::Button, trigger)
                .is_focused()
        );
        harness.key_press(Key::Tab);
        harness.run();
        assert!(
            harness
                .get_by_role_and_label(Role::Document, "build.txt")
                .is_focused()
        );
        harness.key_press(Key::Tab);
        harness.run();
        assert!(
            harness
                .get_by_role_and_label(Role::Document, "settings.txt")
                .is_focused()
        );
    }
}

#[test]
fn changing_the_destination_revokes_consent_and_the_next_preview_forgets_undo_history() {
    let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
    let catalogue = Catalogue::english().unwrap();
    open_preview(
        &mut harness,
        &catalogue,
        AppSettings::from_persisted(Theme::Dark, true),
    )
    .unwrap();
    for _ in 0..2 {
        harness.key_press(Key::Tab);
        harness.run();
    }
    harness.key_press(Key::Tab);
    harness.run();
    let directory = catalogue.text("menu.export_directory");
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, directory)
            .is_focused()
    );
    let save = catalogue.text("menu.export_save");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, save)
            .accesskit_node()
            .is_disabled()
    );
    let path = env!("CARGO_TARGET_TMPDIR");
    harness
        .get_by_role_and_label(Role::TextInput, directory)
        .type_text(path);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, save)
            .accesskit_node()
            .is_disabled()
    );
    harness.key_press(Key::Tab);
    harness.run();
    let warning = catalogue.text("menu.export_confirm");
    assert!(
        harness
            .get_by_role_and_label(Role::CheckBox, warning)
            .is_focused()
    );
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        !harness
            .get_by_role_and_label(Role::Button, save)
            .accesskit_node()
            .is_disabled()
    );
    harness
        .get_by_role_and_label(Role::TextInput, directory)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, directory)
        .type_text("x");
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, save)
            .accesskit_node()
            .is_disabled()
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
    harness.run();
    assert!(harness.query_by_label("build.txt").is_none());
    assert!(harness.query_by_label(save).is_none());
    harness
        .get_by_role_and_label(Role::Button, catalogue.text("menu.preview"))
        .click();
    harness.run();
    assert!(matches!(
        harness.state_mut().shell.credentials_mut().take_command(),
        Some(CredentialCommand::PreviewDiagnostics(_))
    ));
    supply_preview(&mut harness.state_mut().shell).unwrap();
    harness.run();
    let directory = catalogue.text("menu.export_directory");
    harness
        .get_by_role_and_label(Role::TextInput, directory)
        .focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, directory);
    assert!(
        field
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
}

pub(crate) fn open_diagnostics(
    harness: &mut egui_kittest::Harness<'_, super::Fixture>,
    catalogue: &Catalogue,
) {
    harness.run();
    for key in ["menu.help", "menu.diagnostics"] {
        harness
            .get_by_role_and_label(Role::Button, catalogue.text(key))
            .focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();
    }
}

fn open_preview(
    harness: &mut egui_kittest::Harness<'_, super::Fixture>,
    catalogue: &Catalogue,
    settings: AppSettings,
) -> Result<(), tallyline_workflows::api::DiagnosticExportFailure> {
    let selection = settings.display_preferences();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    harness.state_mut().shell.receive(initialised());
    open_diagnostics(harness, catalogue);
    let trigger = catalogue.text("menu.preview");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, trigger)
            .is_focused()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .credentials_mut()
            .take_command()
            .is_none()
    );
    harness.key_press(Key::Space);
    harness.run();
    assert!(matches!(
        harness.state_mut().shell.credentials_mut().take_command(),
        Some(CredentialCommand::PreviewDiagnostics(prefs)) if prefs == selection
    ));
    assert!(!harness.state().shell.busy());
    assert!(!harness.state().shell.credentials().busy());
    assert!(harness.state().commands.is_empty());
    supply_preview(&mut harness.state_mut().shell)?;
    harness.run();
    Ok(())
}

fn supply_preview(
    shell: &mut tallyline_ui::api::ShellState,
) -> Result<(), tallyline_workflows::api::DiagnosticExportFailure> {
    let preview = DiagnosticExportApplication::prepare(
        vec![
            DiagnosticInput::new(DiagnosticSection::Build, "version=0.0.0")?,
            DiagnosticInput::new(DiagnosticSection::Preferences, "theme=dark")?,
        ],
        &DiagnosticPrivacy::new(&[], &[])?,
    )?;
    shell.receive(BackgroundEvent::DiagnosticsPrepared(Ok(preview)));
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_6_r_doc_2__keyboard_save_consumes_the_visible_preview_once_and_reports_only_the_outcome() {
    for (theme, language, written) in [
        (Theme::Light, UiLanguage::English, true),
        (Theme::Dark, UiLanguage::German, false),
        (Theme::HighContrast, UiLanguage::German, true),
    ] {
        let catalogue = Catalogue::english().unwrap().for_language(language);
        let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 2.0).unwrap();
        let settings = AppSettings::from_persisted(theme, true).with_ui_language(language);
        open_preview(&mut harness, &catalogue, settings).unwrap();
        for _ in 0..3 {
            harness.key_press(Key::Tab);
            harness.run();
        }
        let directory = catalogue.text("menu.export_directory");
        let input = harness.get_by_role_and_label(Role::TextInput, directory);
        assert!(input.is_focused());
        let target = env!("CARGO_TARGET_TMPDIR");
        input.type_text(target);
        harness.run();
        assert!(harness.state_mut().shell.take_diagnostic_export().is_none());
        harness.key_press(Key::Tab);
        harness.run();
        let warning = catalogue.text("menu.export_confirm");
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_role_and_label(Role::CheckBox, warning),
            warning,
        )
        .unwrap();
        harness.key_press(Key::Space);
        harness.run();
        assert!(harness.state_mut().shell.take_diagnostic_export().is_none());
        harness.key_press(Key::Tab);
        harness.run();
        let save = catalogue.text("menu.export_save");
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_role_and_label(Role::Button, save),
            save,
        )
        .unwrap();
        harness.key_press(Key::Space);
        harness.run();
        let Some(tallyline_ui::api::model::LocalCommand::SaveDiagnostics { directory, export }) =
            harness.state_mut().shell.take_diagnostic_export()
        else {
            panic!("The acknowledged preview must reach the file worker");
        };
        assert_eq!(directory, target);
        let files = export
            .entries()
            .iter()
            .map(|file| (file.name(), file.text()))
            .collect::<Vec<_>>();
        assert_eq!(
            files,
            [
                ("build.txt", "version=0.0.0"),
                ("settings.txt", "theme=dark")
            ]
        );
        assert!(harness.query_by_label(save).is_none());
        assert!(harness.query_by_label("build.txt").is_none());
        harness.key_press(Key::Space);
        harness.run();
        assert!(harness.state_mut().shell.take_diagnostic_export().is_none());
        harness.state_mut().shell.receive(initialised());
        let result = if written {
            Ok(())
        } else {
            Err(tallyline_workflows::api::DiagnosticExportFailure::StorageUnavailable)
        };
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::DiagnosticsSaved(result));
        harness.run();
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 320.0));
        let status = if written {
            "menu.export_saved"
        } else {
            "menu.export_failed"
        };
        assert_eq!(
            harness
                .get_by_role_and_label(Role::Label, catalogue.text(status))
                .accesskit_node()
                .live(),
            Live::Polite
        );
        assert!(harness.state_mut().shell.take_diagnostic_export().is_none());
        assert!(harness.state().commands.is_empty());
        let message = harness.get_by_role_and_label(Role::Label, catalogue.text(status));
        assert!(
            viewport.contains_rect(message.rect()),
            "{theme:?} {:?}",
            message.rect()
        );
    }
}

#[path = "connection_test.rs"]
mod connection_test;
#[path = "panel_usage.rs"]
mod panel_usage;
