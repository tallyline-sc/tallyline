// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Non-modal capture notices on the queue page.

use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::FolderLocation;
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{AppSettings, Theme, ToneNotice, ToneSource, UiLanguage};

#[test]
fn tone_notices_follow_the_queue_without_opening_it_or_revealing_paths() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    let folder = ToneSource::Folder(
        FolderLocation::from_resolved("private-input".into(), "private-target".into())
            .ok_or("folder")?,
    );
    let snapshot = || {
        BackgroundEvent::CaptureToneNotices(vec![
            (folder.clone(), ToneNotice::Both),
            (folder.clone(), ToneNotice::Both),
            (ToneSource::Clipboard, ToneNotice::LowContrast),
            (ToneSource::Drop, ToneNotice::ClippedHighlights),
        ])
    };
    assert!(!format!("{:?}", snapshot()).contains("private-"));
    harness.run();
    harness.get_by_label("Search terminals").focus();
    harness.run();
    harness.state_mut().shell.receive(snapshot());
    harness.run();
    assert_eq!(harness.state().shell.view(), View::Reference);
    assert!(harness.get_by_label("Search terminals").is_focused());
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    let both =
        "Screenshot folder 1 · Recent captures have low contrast and lost detail in bright areas.";
    harness.get_by_role_and_label(Role::Group, "Screenshot folder 1");
    harness.get_by_role_and_label(Role::Button, "Hide these hints for folder 1");
    let label = harness.get_by_role_and_label(Role::Label, both);
    assert_eq!(label.accesskit_node().live(), Live::Polite);
    harness.get_by_label("Clipboard · Recent captures look washed out.");
    harness.get_by_label("Dropped images · Recent captures have lost detail in bright areas.");
    let dismiss = "Hide these hints for the clipboard";
    harness.get_by_role_and_label(Role::Button, dismiss).focus();
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, dismiss);
    assert!(button.is_focused());
    assert!(button.rect().bottom() <= 320.0);
    harness.key_press(Key::Space);
    harness.run();
    let next = harness.get_by_role_and_label(Role::Button, "Hide these hints for dropped images");
    assert!(next.is_focused());
    assert!(next.rect().bottom() <= 320.0);
    harness.state_mut().shell.receive(snapshot());
    harness.run();
    assert!(
        harness
            .query_by_label("Clipboard · Recent captures look washed out.")
            .is_none()
    );
    harness.get_by_label(both);
    let german = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(german));
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    harness.get_by_label_contains(catalogue.text("queue.tone_both"));
    harness.get_by_label_contains(catalogue.text("queue.tone_clipped"));
    assert!(
        harness
            .get_by_role_and_label(Role::Button, catalogue.text("queue.tone_hide_drop"))
            .is_focused()
    );
    assert!(
        harness
            .query_by_label_contains(catalogue.text("queue.tone_low"))
            .is_none()
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureToneNotices(Vec::new()));
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, catalogue.text("menu.queue"))
            .is_focused()
    );
    assert!(
        harness
            .query_by_label_contains(catalogue.text("queue.tone_both"))
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_same_finding_names_each_source_in_its_live_announcement() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 1.0)?;
    harness.state_mut().shell.show_submission_queue();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureToneNotices(vec![
            (ToneSource::Clipboard, ToneNotice::LowContrast),
            (ToneSource::Drop, ToneNotice::LowContrast),
        ]));
    harness.run();
    for source in ["Clipboard", "Dropped images"] {
        let announcement = format!("{source} · Recent captures look washed out.");
        let node = harness.get_by_role_and_label(Role::Label, &announcement);
        assert_eq!(node.accesskit_node().live(), Live::Polite);
    }
    Ok(())
}

#[test]
fn keyboard_focus_follows_the_source_across_updates_and_returns_to_the_queue() -> Result<(), String>
{
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Light, 1.0)?;
    harness.state_mut().shell.show_submission_queue();
    let drop_notice = || (ToneSource::Drop, ToneNotice::LowContrast);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureToneNotices(vec![
            (ToneSource::Clipboard, ToneNotice::LowContrast),
            drop_notice(),
        ]));
    harness.run();
    let hide = "Hide these hints for dropped images";
    harness.get_by_role_and_label(Role::Button, hide).focus();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, hide)
            .is_focused()
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureToneNotices(vec![drop_notice()]));
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, hide)
            .is_focused()
    );
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Queue and history")
            .is_focused()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}
