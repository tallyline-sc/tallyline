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
        let selection = settings.display_preferences();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(settings));
        harness.state_mut().shell.receive(initialised());
        harness.run();
        harness.get_by_label(catalogue.text("menu.help")).focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();
        let menu = catalogue.text("menu.diagnostics");
        harness.get_by_role_and_label(Role::Button, menu).focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();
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

        let preview = DiagnosticExportApplication::prepare(
            vec![
                DiagnosticInput::new(DiagnosticSection::Build, "version=0.0.0").unwrap(),
                DiagnosticInput::new(DiagnosticSection::Preferences, "theme=dark").unwrap(),
            ],
            &DiagnosticPrivacy::new(&[], &[]).unwrap(),
        )
        .unwrap();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::DiagnosticsPrepared(Ok(preview)));
        harness.run();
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
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
        harness.run();
        assert!(harness.query_by_label("build.txt").is_none());
    }
}
