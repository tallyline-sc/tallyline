// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Restore focus only when a local commit removes the active action.

use super::{SAVE, activate, comparison, request};
use crate::captures;
use egui::Role;
use egui_kittest::kittest::Queryable;
use tallyline_capture::api::model::FolderEvidence;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_ui::api::model::{BackgroundEvent, OcrSaveOutcome};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

#[test]
fn committing_a_focused_save_reveals_the_remaining_queue_or_its_menu() -> Result<(), String> {
    for (extra, target) in [(0, "Queue and history"), (2, "Next image")] {
        let mut harness = comparison()?;
        let result = request(&mut harness)?;
        harness.state_mut().shell.receive(result);
        harness.run();
        activate(&mut harness, SAVE);
        let shell = &mut harness.state_mut().shell;
        let save = shell.take_ocr_save().ok_or("save")?;
        for id in 3..(3 + extra) {
            shell.receive(captures::admission(id, FolderEvidence::default()));
        }
        harness.run();
        assert!(harness.get_by_label(SAVE).is_focused());
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::OcrSaved {
                ticket: save.ticket(),
                result: Ok(OcrSaveOutcome::Created(ReportId(12))),
            });
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, target);
        assert!(button.is_focused(), "{target}");
        assert!(
            crate::input_frame_paint::visible(&harness, button.rect()),
            "{target}"
        );
    }
    Ok(())
}

#[test]
fn the_last_import_disappearing_on_home_only_redirects_its_own_focus() -> Result<(), String> {
    for (selected, target) in [
        ("Review 2 imported images", "Home"),
        ("Settings", "Settings"),
    ] {
        let mut harness = comparison()?;
        let result = request(&mut harness)?;
        harness.state_mut().shell.receive(result);
        harness.run();
        activate(&mut harness, SAVE);
        let shell = &mut harness.state_mut().shell;
        let save = shell.take_ocr_save().ok_or("save")?;
        shell.receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, true)
                .with_ui_language(UiLanguage::English),
        ));
        shell.leave_settings();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, selected)
            .focus();
        harness.run();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::OcrSaved {
                ticket: save.ticket(),
                result: Ok(OcrSaveOutcome::Created(ReportId(12))),
            });
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, target);
        assert!(button.is_focused(), "{target}");
        assert!(
            crate::input_frame_paint::visible(&harness, button.rect()),
            "{target}"
        );
        assert!(harness.query_by_label("Review 2 imported images").is_none());
    }
    Ok(())
}
