// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local storage inspection independently of support export and public connectivity.

use super::open_diagnostics;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, LocalCommand};
use tallyline_workflows::api::model::{
    AppSettings, PanelCopyFailure, PanelFootprint, PanelUsage, Theme, UiLanguage,
};

#[test]
fn the_keyboard_check_reveals_aggregate_sizes_without_export_or_network_activity()
-> Result<(), String> {
    let catalogue = Catalogue::english().map_err(|error| error.to_string())?;
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    let settings = AppSettings::from_persisted(Theme::HighContrast, true)
        .with_ui_language(UiLanguage::English);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    open_diagnostics(&mut harness, &catalogue);
    assert!(harness.state_mut().shell.take_panel_usage().is_none());
    harness.get_by_role_and_label(Role::Region, "Masked OCR files");
    let label = "Check file sizes";
    harness.get_by_role_and_label(Role::Button, label).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    assert!(matches!(
        shell.take_panel_usage(),
        Some(LocalCommand::CheckPanelUsage)
    ));
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, label)
            .accesskit_node()
            .is_busy()
    );
    assert!(harness.state_mut().shell.take_panel_usage().is_none());
    let usage = PanelUsage {
        open: PanelFootprint {
            files: 2,
            bytes: 42_750,
        },
        unassigned: PanelFootprint {
            files: 1,
            bytes: 650,
        },
        pending: PanelFootprint { files: 0, bytes: 0 },
        missing: 3,
        unavailable: 1,
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::PanelUsageChecked(Ok(usage)));
    harness.run();
    harness.get_by_label("Files without a draft stay on this device. A retry can reuse a complete pair only after checking its contents.");
    let status = "Missing files · 3. Unmeasured entries · 1.";
    let result = harness.get_by_role_and_label(Role::Label, status);
    assert_eq!(result.accesskit_node().live(), Live::Polite);
    assert!(harness.ctx.content_rect().contains_rect(result.rect()));
    for line in [
        "Open drafts · 2 / 42,750 bytes",
        "Unassigned · 1 / 650 bytes",
        "Temporary · 0 / 0 bytes",
    ] {
        harness.get_by_role_and_label(Role::Label, line);
    }
    let button = harness.get_by_role_and_label(Role::Button, label);
    crate::control_paint::assert_focused_visible(&harness, &button, label)?;
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_connection_test().is_none());
    assert!(shell.take_diagnostic_export().is_none());
    assert!(shell.credentials_mut().take_command().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_check_distinguishes_unavailable_storage_from_zero_and_reformats_existing_counts()
-> Result<(), String> {
    let catalogue = Catalogue::english().map_err(|error| error.to_string())?;
    let mut harness = crate::shell(egui::vec2(800.0, 640.0))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::Light, true),
        ));
    open_diagnostics(&mut harness, &catalogue);
    let label = catalogue.text("menu.panel_check");
    for result in [
        Err(PanelCopyFailure::Unavailable),
        Ok(PanelUsage {
            open: PanelFootprint {
                files: 1,
                bytes: 42_750,
            },
            ..PanelUsage::default()
        }),
    ] {
        harness.get_by_role_and_label(Role::Button, label).focus();
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
        let shell = &mut harness.state_mut().shell;
        assert!(shell.take_panel_usage().is_some());
        shell.receive(BackgroundEvent::PanelUsageChecked(result));
        harness.run();
        let failure = harness.query_by_label(catalogue.text("menu.panel_failed"));
        assert_eq!(failure.is_some(), result.is_err());
        assert_eq!(
            harness.query_by_label("Temporary · 0 / 0 bytes").is_some(),
            result.is_ok()
        );
    }
    let settings =
        AppSettings::from_persisted(Theme::Light, true).with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Dateien ohne Entwurf")
            .is_none()
    );
    let expected = crate::translation::german(
        include_str!("../../languages/de-DE/menu.ftl"),
        "menu-panel_open",
        &[("files", "1"), ("bytes", "42.750")],
    )
    .ok_or("German totals")?;
    harness.get_by_label(&expected);
    assert!(harness.state_mut().shell.take_panel_usage().is_none());
    Ok(())
}
