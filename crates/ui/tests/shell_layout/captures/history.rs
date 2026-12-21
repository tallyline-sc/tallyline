// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The queue separates prior refusals from the latest scan.

use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::model::{BackgroundEvent, ImportIssue, ImportState, ImportSummary};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

#[test]
fn startup_refusals_are_passive_localised_and_independent_of_scan_counts() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.run();
    harness.get_by_label("Search terminals").focus();
    harness.run();
    let counts = [
        (ImportIssue::Hdr, 2),
        (ImportIssue::Interrupted, 1),
        (ImportIssue::FileSize, 0),
    ]
    .into();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ImportHistory(counts));
    harness.run();
    assert!(harness.get_by_label("Search terminals").is_focused());
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    let title = "Files already set aside at last startup · 3";
    let header = harness.get_by_role_and_label(Role::Label, title);
    assert_eq!(header.accesskit_node().live(), Live::Polite);
    let id = header.accesskit_node().id();
    harness.get_by_label("Image decoding interrupted. No automatic retry. · 1");
    harness.get_by_label("Unsupported HDR format. Use an SDR copy. · 2");
    assert!(harness.query_by_label_contains("File too large").is_none());
    assert!(harness.query_by_label_contains("Imported 0").is_none());
    let latest = ImportSummary {
        state: ImportState::Complete,
        imported: 1,
        skipped: 0,
        older: 0,
        issues: [(ImportIssue::Hdr, 2)].into(),
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(latest));
    harness.run();
    let hdr = "Unsupported HDR format. Use an SDR copy. · 2";
    harness
        .get_by_role_and_label(Role::Group, "At last startup")
        .get_by_label(hdr);
    let recent = harness.get_by_role_and_label(Role::Group, "Last folder scan");
    recent.get_by_label_contains("Imported 1 · Skipped 0");
    recent.get_by_label(hdr);
    assert_eq!(harness.get_by_label(title).accesskit_node().id(), id);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let source = include_str!("../../../languages/de-DE/queue.ftl");
    let label = crate::translation::german(
        source,
        "queue-capture_count",
        &[
            ("reason", catalogue.text("queue.capture_at_start")),
            ("count", "3"),
        ],
    )
    .ok_or("missing translated startup count")?;
    assert_eq!(harness.get_by_label(&label).accesskit_node().id(), id);
    harness.get_by_label_contains(catalogue.text("queue.capture_interrupted"));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ImportHistory(Default::default()));
    harness.run();
    assert!(harness.query_by_label(&label).is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
