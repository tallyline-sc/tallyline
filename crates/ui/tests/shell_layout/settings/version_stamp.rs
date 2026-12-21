// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard editing of the game version check interval.

use crate::Fixture;
use egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, SettingsCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, VersionStampMaxAge};

const FIELD: &str = "Maximum age (0 to 30) (min)";
const SAVE: &str = "Save version limit";

fn enter_minutes(harness: &mut Harness<'_, Fixture>, text: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, FIELD)
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, FIELD)
        .type_text(text);
    harness.run();
}

fn activate(harness: &mut Harness<'_, Fixture>, label: &str) -> Result<(), String> {
    harness.get_by_label(label).focus();
    harness.run();
    crate::control_paint::assert_focused_visible(harness, &harness.get_by_label(label), label)?;
    harness.key_press(Key::Space);
    harness.run();
    Ok(())
}

#[test]
fn version_limit_is_validated_and_committed_before_it_replaces_the_saved_value()
-> Result<(), String> {
    let mut harness =
        super::super::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 2.)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    for invalid in ["31", "-1", "3.5", "+5"] {
        enter_minutes(&mut harness, invalid);
        activate(&mut harness, SAVE)?;
        assert!(harness.state().commands.is_empty());
        let error = harness.get_by_label("Enter a whole number from 0 to 30.");
        assert_eq!(error.accesskit_node().live(), egui::accesskit::Live::Polite);
        assert!(
            harness
                .get_by_role_and_label(Role::TextInput, FIELD)
                .is_focused()
        );
    }
    let limit = VersionStampMaxAge::new(0).ok_or("zero minutes")?;
    for outcome in [
        BackgroundEvent::Failure(BackgroundFailure::SettingsSave),
        BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, true)
                .with_version_stamp_max_age(limit),
        ),
    ] {
        enter_minutes(&mut harness, "0");
        activate(&mut harness, SAVE)?;
        assert_eq!(
            harness.state_mut().commands.pop(),
            Some(SettingsCommand::ChangeVersionStampMaxAge(limit))
        );
        assert!(harness.state().commands.is_empty());
        assert_eq!(
            harness
                .state()
                .shell
                .settings()
                .version_stamp_max_age()
                .minutes(),
            30
        );
        assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
        harness.get_by_label("Saved limit · 30 min");
        harness.state_mut().shell.receive(outcome);
        harness.run();
    }
    harness.get_by_label("Saved limit · 0 min");
    assert_eq!(
        harness.state().shell.settings().version_stamp_max_age(),
        limit
    );
    Ok(())
}

#[test]
fn a_language_change_keeps_the_pending_minutes_and_the_saved_limit_separate() -> Result<(), String>
{
    let mut harness = super::super::configured_shell(egui::vec2(800., 640.), Theme::Dark, 2.)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    enter_minutes(&mut harness, "17");
    let settings =
        AppSettings::from_persisted(Theme::Dark, false).with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings.clone()));
    harness.run();
    let german = Catalogue::german().map_err(|error| error.to_string())?;
    harness
        .get_by_role_and_label(Role::Group, german.text("settings.version_title"))
        .get_by_label_contains("30 min");
    let label = format!("{} (min)", german.text("settings.version_age"));
    let field = harness.get_by_role_and_label(Role::TextInput, &label);
    assert_eq!(field.accesskit_node().value().as_deref(), Some("17"));
    assert!(field.is_focused());
    activate(&mut harness, german.text("settings.version_save"))?;
    let limit = VersionStampMaxAge::new(17).ok_or("17 minutes")?;
    assert_eq!(
        harness.state_mut().commands.pop(),
        Some(SettingsCommand::ChangeVersionStampMaxAge(limit))
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            settings.with_version_stamp_max_age(limit),
        ));
    harness.run();
    harness
        .get_by_role_and_label(Role::Group, german.text("settings.version_title"))
        .get_by_label_contains("17 min");
    Ok(())
}
