// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Home presents a single keyboard route that matches the reference state.

use egui_kittest::kittest::Queryable;
use tallyline_reference_data::api::model::{EndpointData, Terminal, TerminalText};
use tallyline_shared_kernel::api::model::TerminalId;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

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
                AppSettings::from_persisted(theme, true).with_ui_scale(UiScale::Percent200),
            ));
            if loaded {
                shell.receive(super::age::cached_event(EndpointData::Terminals(vec![
                    terminal(true),
                ]))?);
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

#[test]
fn empty_screenshot_drafts_are_named_only_after_loading_and_keep_the_action_visible()
-> Result<(), String> {
    let labels = Catalogue::english().map_err(|error| error.to_string())?;
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for language in [UiLanguage::English, UiLanguage::German] {
            let catalogue = labels.for_language(language);
            let empty = catalogue.text("home.no_screenshots");
            let action = catalogue.text("home.reference_action");
            let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 1.0)?;
            let shell = &mut harness.state_mut().shell;
            shell.receive(BackgroundEvent::SettingsLoaded(
                AppSettings::from_persisted(theme, true)
                    .with_ui_language(language)
                    .with_ui_scale(UiScale::Percent200),
            ));
            shell.leave_settings();
            harness.run();
            assert!(
                harness
                    .query_by_role_and_label(egui::Role::Region, empty)
                    .is_none()
            );
            harness
                .get_by_role_and_label(egui::Role::Button, action)
                .focus();
            harness.run();
            harness
                .state_mut()
                .shell
                .receive(BackgroundEvent::ReportsLoaded {
                    reports: Vec::new(),
                    selected: None,
                });
            harness.run();
            let region = harness.get_by_role_and_label(egui::Role::Region, empty);
            let button = region.get_by_role_and_label(egui::Role::Button, action);
            let heading = region.get_by_role_and_label(egui::Role::Label, empty);
            assert!(heading.rect().bottom() <= button.rect().top());
            assert!(button.rect().height() >= 24.0);
            crate::control_paint::assert_focused_visible(&harness, &button, action)?;
            harness.key_press(egui::Key::Space);
            harness.run();
            assert_eq!(harness.state().shell.view(), View::Reference);
            assert!(harness.state().commands.is_empty());
            assert!(
                harness
                    .state_mut()
                    .shell
                    .manual_mut()
                    .take_command()
                    .is_none()
            );
        }
    }
    Ok(())
}

pub(super) fn terminal(live: bool) -> Terminal {
    Terminal::new(
        TerminalId(11),
        TerminalText {
            name: "Depot".to_owned(),
            nickname: "DP".to_owned(),
            display_name: "Shop".to_owned(),
            location: "Pyro".to_owned(),
        },
        live,
    )
}

#[test]
fn incomplete_or_filtered_reference_data_keeps_the_terminal_refresh_route() -> Result<(), String> {
    let mut harness = super::shell(egui::vec2(800.0, 640.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::Light, true),
    ));
    shell.leave_settings();
    for cached in [
        EndpointData::Commodities(Vec::new()),
        EndpointData::Terminals(Vec::new()),
        EndpointData::Terminals(vec![terminal(false)]),
    ] {
        harness
            .state_mut()
            .shell
            .receive(super::age::cached_event(cached)?);
        harness.run();
        harness.get_by_role_and_label(egui::Role::Button, "Check reference data");
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Button, "Open manual entry")
                .is_none()
        );
    }
    Ok(())
}
