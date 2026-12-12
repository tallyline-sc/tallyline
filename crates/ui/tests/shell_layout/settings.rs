// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Coherent Settings topic regions in the actual shell.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::Fixture;
use tallyline_workflows::api::model::Theme;

#[test]
fn language_and_scale_targets_remain_separate_at_minimum_zoom() -> Result<(), String> {
    use tallyline_workflows::api::model::UiScale;

    let zoom = f32::from(UiScale::Percent80.percent()) / 100.0;
    let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), Theme::Light, zoom)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), zoom);
    let mut previous = Vec::new();
    let scales = UiScale::ALL.map(|scale| format!("{}%", scale.percent()));
    for label in ["Follow system", "English (UK)", "Deutsch"]
        .into_iter()
        .chain(scales.iter().map(String::as_str))
    {
        let target = harness.get_by_label(label).rect();
        let size = target.size() * zoom;
        assert!(size.x >= 24.0 && size.y >= 24.0, "{label}: {size:?}");
        for other in &previous {
            assert!(
                !target.intersect(*other).is_positive(),
                "{label}: {target:?} overlaps {other:?}"
            );
        }
        previous.push(target);
    }
    Ok(())
}

#[test]
fn keyboard_size_choice_applies_only_after_saving_and_survives_reload() -> Result<(), String> {
    use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, SettingsCommand};
    use tallyline_workflows::api::model::{AppSettings, UiScale};

    let size = egui::vec2(800.0, 640.0);
    let mut harness = super::shell(size)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    for scale in UiScale::ALL {
        harness.get_by_label(&format!("{}%", scale.percent()));
    }
    let saved = AppSettings::default().with_ui_scale(UiScale::Percent200);
    for result in [
        BackgroundEvent::Failure(BackgroundFailure::SettingsSave),
        BackgroundEvent::SettingsLoaded(saved.clone()),
    ] {
        harness.get_by_label("200%").focus();
        harness.run();
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_label("200%"),
            "200%",
        )?;
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(
            harness.state_mut().commands.pop(),
            Some(SettingsCommand::ChangeUiScale(UiScale::Percent200))
        );
        assert_eq!(harness.ctx.zoom_factor(), 1.0);
        harness.state_mut().shell.receive(result);
        harness.run();
    }
    assert_eq!(harness.ctx.zoom_factor(), 2.0);
    harness.ctx.set_zoom_factor(1.5);
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(saved.clone()));
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), 1.5);
    harness.get_by_label("200%").focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), 2.0);
    assert!(harness.state().commands.is_empty());
    let mut restarted = super::shell(size)?;
    restarted
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(saved));
    restarted.state_mut().shell.show_settings();
    restarted.run();
    assert_eq!(restarted.ctx.zoom_factor(), 2.0);
    restarted.get_by_label("100%").focus();
    restarted.run();
    crate::control_paint::assert_focused_visible(
        &restarted,
        &restarted.get_by_label("100%"),
        "100%",
    )?;
    restarted.key_press(egui::Key::Space);
    restarted.run();
    assert_eq!(
        restarted.state_mut().commands.pop(),
        Some(SettingsCommand::ChangeUiScale(UiScale::Percent100))
    );
    restarted
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
    restarted.run();
    assert_eq!(restarted.ctx.zoom_factor(), 1.0);
    Ok(())
}

#[test]
fn language_switch_retains_the_current_view_focus_and_pending_decimal() -> Result<(), String> {
    use tallyline_ui::api::Catalogue;
    use tallyline_ui::api::model::{BackgroundEvent, SettingsCommand, View};
    use tallyline_workflows::api::model::{AppSettings, UiLanguage};
    let de = Catalogue::german().map_err(|error| error.to_string())?;
    for zoom in [1.0, 2.0] {
        let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, zoom)?;
        harness.state_mut().shell.show_settings();
        harness.run();
        let editor = "Absolute SCU minimum (0 to 16) (SCU)";
        harness
            .get_by_role_and_label(egui::Role::TextInput, editor)
            .focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::TextInput, editor)
            .type_text("12.34");
        harness.run();
        let german = de.text("settings.language_german");
        harness.get_by_label(german).focus();
        harness.run();
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_label(german),
            german,
        )?;
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(
            harness.state_mut().commands.pop(),
            Some(SettingsCommand::ChangeUiLanguage(UiLanguage::German))
        );
        harness.run();
        harness.get_by_role_and_label(egui::Role::Group, "Language");
        let settings =
            AppSettings::from_persisted(Theme::Dark, false).with_ui_language(UiLanguage::German);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(settings));
        harness.run();
        assert_eq!(harness.state().shell.view(), View::Settings);
        harness.get_by_role_and_label(egui::Role::Group, de.text("settings.language"));
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_label(german),
            german,
        )?;
        let field = format!("{} (SCU)", de.text("settings.stock_minimum"));
        assert_eq!(
            harness
                .get_by_role_and_label(egui::Role::TextInput, &field)
                .accesskit_node()
                .value()
                .as_deref(),
            Some("12.34")
        );
        assert!(harness.state_mut().commands.is_empty());
    }
    Ok(())
}

#[test]
fn settings_exposes_one_named_region_per_topic_without_collapsed_safety_controls()
-> Result<(), String> {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for zoom in [1.0, 2.0] {
            let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, zoom)?;
            harness.state_mut().shell.show_settings();
            harness.run();
            for label in [
                "Language",
                "Theme",
                "Text and controls",
                "SCU review tolerance",
                "Submission mode and observation age",
                "Release updates",
                "UEX environment mapping",
                "Game log witness",
            ] {
                let section = harness.get_by_role_and_label(egui::Role::Group, label);
                assert_eq!(
                    section
                        .get_all_by_role_and_label(egui::Role::Label, label)
                        .count(),
                    1
                );
            }
            harness.get_by_role_and_label(
                egui::Role::TextInput,
                "Absolute SCU minimum (0 to 16) (SCU)",
            );
        }
    }
    Ok(())
}

#[test]
fn invalid_stock_feedback_stays_in_its_topic_and_fits_the_actual_shell_clip() -> Result<(), String>
{
    let invalid = "Enter a whole percentage from 0 to 20 and an exact SCU minimum from 0 to 16. Looser or invalid values are not applied.";
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for zoom in [1.0, 2.0] {
            let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, zoom)?;
            harness.state_mut().shell.show_settings();
            harness.run();
            harness
                .get_by_role_and_label(egui::Role::TextInput, "SCU percentage (0 to 20) (%)")
                .focus();
            harness.run();
            harness
                .get_by_role_and_label(egui::Role::TextInput, "SCU percentage (0 to 20) (%)")
                .type_text("5000");
            harness.run();
            assert!(harness.state().commands.is_empty());
            harness.get_by_label("Save SCU tolerance").focus();
            harness.run();
            crate::control_paint::assert_focused_visible(
                &harness,
                &harness.get_by_label("Save SCU tolerance"),
                "Save SCU tolerance",
            )?;
            harness.key_press(egui::Key::Space);
            harness.run();
            assert!(harness.state().commands.is_empty());
            assert!(!harness.state().shell.busy());
            harness
                .get_by_role_and_label(egui::Role::Group, "SCU review tolerance")
                .get_by_label(invalid);
            let (clip, painted) = crate::control_paint::text_bounds(&harness, invalid)
                .ok_or_else(|| format!("Missing painted inline validation: {theme:?} {zoom}"))?;
            assert!(
                clip.contains_rect(painted),
                "{theme:?} {zoom}: feedback={painted:?} clip={clip:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn settings_fields_and_actions_paint_completely_when_focused_in_each_theme_and_scale()
-> Result<(), String> {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for zoom in [1.0, 2.0] {
            let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, zoom)?;
            harness.state_mut().shell.show_settings();
            harness.run();
            assert_eq!(harness.ctx.pixels_per_point(), zoom);
            for (role, label, painted_text) in [
                (egui::Role::RadioButton, "100%", "100%"),
                (egui::Role::RadioButton, "200%", "200%"),
                (
                    egui::Role::TextInput,
                    "Absolute SCU minimum (0 to 16) (SCU)",
                    "16",
                ),
                (
                    egui::Role::Button,
                    "Save SCU tolerance",
                    "Save SCU tolerance",
                ),
                (
                    egui::Role::RadioButton,
                    "Production for future releases",
                    "Production for future releases",
                ),
                (
                    egui::Role::CheckBox,
                    "Check for release updates daily",
                    "Check for release updates daily",
                ),
                (egui::Role::TextInput, "Game channel directory", ""),
                (
                    egui::Role::Button,
                    "Use channel and switch witness off",
                    "Use channel and switch witness off",
                ),
                (
                    egui::Role::Button,
                    "Refresh witness facts",
                    "Refresh witness facts",
                ),
            ] {
                harness.get_by_role_and_label(role, label).focus();
                harness.run();
                let node = harness.get_by_role_and_label(role, label);
                if role == egui::Role::TextInput {
                    assert_input_visible(&harness, label, painted_text)?;
                } else {
                    crate::control_paint::assert_focused_visible(&harness, &node, painted_text)?;
                }
            }
            assert!(harness.state().commands.is_empty());
        }
    }
    Ok(())
}

fn assert_input_visible(
    harness: &Harness<'_, Fixture>,
    label: &str,
    value: &str,
) -> Result<(), String> {
    let node = harness.get_by_role_and_label(egui::Role::TextInput, label);
    assert!(node.is_focused(), "{label} has actual focus");
    assert!(!node.accesskit_node().is_disabled(), "{label} is enabled");
    let control = node.rect();
    let viewport = harness.ctx.input(|input| input.content_rect());
    assert!(viewport.contains_rect(control));
    assert!(control.bottom() <= harness.get_by_label("Saved submissions: 0").rect().top());
    assert!(
        crate::input_frame_paint::visible(harness, control),
        "Missing complete input frame: {label}"
    );
    let texts: &[&str] = if label == "Game channel directory" {
        &["Game channel directory"]
    } else {
        &["Absolute SCU minimum (0 to 16)", value, "SCU"]
    };
    for text in texts {
        let (clip, painted) = crate::control_paint::text_bounds(harness, text)
            .ok_or_else(|| format!("Missing input paint: {label}"))?;
        assert!(
            clip.contains_rect(painted),
            "{label}: paint={painted:?} effective clip={clip:?}"
        );
    }
    Ok(())
}

#[test]
fn settings_activation_proof_refuses_a_disabled_save_after_its_command() -> Result<(), String> {
    let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), Theme::Light, 2.0)?;
    harness.state_mut().shell.show_settings();
    harness.run();
    harness.get_by_label("Save SCU tolerance").focus();
    harness.run();
    crate::control_paint::assert_focused_visible(
        &harness,
        &harness.get_by_label("Save SCU tolerance"),
        "Save SCU tolerance",
    )?;
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(harness.state().shell.busy());
    assert_eq!(harness.state().commands.len(), 1);
    let control = harness.get_by_label("Save SCU tolerance");
    assert!(control.accesskit_node().is_disabled());
    assert!(
        crate::control_paint::assert_focused_visible(&harness, &control, "Save SCU tolerance",)
            .is_err()
    );
    Ok(())
}
