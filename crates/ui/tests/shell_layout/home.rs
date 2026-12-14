// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Home presents a single keyboard route that matches the reference state.

use egui_kittest::kittest::Queryable;
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{AppSettings, Theme};

#[test]
fn home_guides_the_first_step_without_starting_a_request() -> Result<(), String> {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for (loaded, action, destination) in [
            (false, "Check reference data", View::Reference),
            (true, "Open manual entry", View::Manual),
        ] {
            let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 2.0)?;
            let shell = &mut harness.state_mut().shell;
            shell.receive(BackgroundEvent::SettingsLoaded(
                AppSettings::from_persisted(theme, true),
            ));
            if loaded {
                shell.receive(super::age::reference_event()?);
            }
            shell.leave_settings();
            harness.run();
            assert_eq!(harness.state().shell.view(), View::Home);
            let button = harness.get_by_role_and_label(egui::Role::Button, action);
            assert!(button.rect().height() >= 24.0);
            button.focus();
            harness.run();
            let rect = harness
                .get_by_role_and_label(egui::Role::Button, action)
                .rect();
            assert!(rect.bottom() <= harness.get_by_label("Saved submissions: 0").rect().top());
            harness.key_press(egui::Key::Space);
            harness.run();
            assert_eq!(harness.state().shell.view(), destination);
            assert!(harness.state().commands.is_empty());
        }
    }
    Ok(())
}
