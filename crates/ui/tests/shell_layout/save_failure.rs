// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! AccessKit feedback and keyboard retry after a failed language change.

use egui::Key;
use egui::accesskit::{Live, Role};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, SettingsCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17a_q_tree__failed_language_save_exposes_a_live_notice_and_keeps_retry_focus()
-> Result<(), String> {
    use egui_kittest::kittest::{NodeT, Queryable};

    let source = Catalogue::english().map_err(|error| error.to_string())?;
    for (saved, requested, key) in [
        (
            UiLanguage::English,
            UiLanguage::German,
            "settings.language_german",
        ),
        (
            UiLanguage::German,
            UiLanguage::English,
            "settings.language_english",
        ),
    ] {
        let catalogue = source.for_language(saved);
        let choice = catalogue.text(key);
        let failure = catalogue.text("feedback.settings_save");
        let mut harness = super::shell(egui::vec2(800.0, 640.0))?;
        let settings = AppSettings::from_persisted(Theme::Light, false).with_ui_language(saved);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(settings));
        harness.state_mut().shell.show_settings();
        harness.run();
        assert!(harness.query_by_label(failure).is_none());
        harness
            .get_by_role_and_label(Role::RadioButton, choice)
            .focus();
        harness.run();
        harness
            .get_by_role_and_label(Role::RadioButton, choice)
            .click_accesskit();
        harness.run();
        let change = SettingsCommand::ChangeUiLanguage(requested);
        assert_eq!(
            harness.state().commands.as_slice(),
            std::slice::from_ref(&change)
        );
        assert!(harness.state().shell.busy());

        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::Failure(BackgroundFailure::SettingsSave));
        harness.run();
        let notice = harness
            .get_by_role_and_label(Role::Label, failure)
            .accesskit_node();
        assert_ne!(notice.live(), Live::Off, "Silent save failure in {saved:?}");
        let notice_id = notice.id();
        harness.step();
        let retained = harness
            .get_by_role_and_label(Role::Label, failure)
            .accesskit_node();
        assert_eq!(
            retained.id(),
            notice_id,
            "A repaint replaced the live notice"
        );
        assert_eq!(harness.state().shell.settings().ui_language(), saved);
        let retry = harness.get_by_role_and_label(Role::RadioButton, choice);
        crate::control_paint::assert_focused_visible(&harness, &retry, choice)?;
        assert_eq!(
            harness.state().commands.len(),
            1,
            "The failure retried itself"
        );

        harness.key_press(Key::Space);
        harness.run();
        assert_eq!(harness.state().commands.len(), 2);
        assert_eq!(harness.state().commands.last(), Some(&change));
    }
    Ok(())
}
