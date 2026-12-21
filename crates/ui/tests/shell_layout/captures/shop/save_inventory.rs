// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A save attempt can publish pairs even if it never creates a report.

use super::{SAVE, activate, comparison, request};
use crate::diagnostics::open_diagnostics;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, LocalCommand, OcrSaveOutcome};
use tallyline_workflows::api::model::{OcrDraftError, PanelFootprint, PanelUsage};

const CHECK: &str = "Check file sizes";
const TOTAL: &str = "Unassigned · 1 / 650 bytes";

fn inventory() -> BackgroundEvent {
    BackgroundEvent::PanelUsageChecked(Ok(PanelUsage {
        unassigned: PanelFootprint {
            files: 1,
            bytes: 650,
        },
        ..PanelUsage::default()
    }))
}

#[test]
fn the_next_save_retires_the_last_inventory_even_without_a_new_draft() -> Result<(), String> {
    let catalogue = Catalogue::english().map_err(|error| error.to_string())?;
    for result in [
        Ok(OcrSaveOutcome::Created(ReportId(12))),
        Ok(OcrSaveOutcome::Choose(vec![ReportId(9)])),
        Err(OcrDraftError::Unavailable),
    ] {
        let mut harness = comparison()?;
        let preview = request(&mut harness)?;
        harness.state_mut().shell.receive(preview);
        open_diagnostics(&mut harness, &catalogue);
        activate(&mut harness, CHECK);
        let shell = &mut harness.state_mut().shell;
        assert!(matches!(
            shell.take_panel_usage(),
            Some(LocalCommand::CheckPanelUsage)
        ));
        shell.receive(inventory());
        harness.run();
        harness.get_by_label(TOTAL);

        harness.state_mut().shell.show_submission_queue();
        harness.run();
        activate(&mut harness, SAVE);
        let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
        open_diagnostics(&mut harness, &catalogue);
        assert!(harness.query_by_label(TOTAL).is_none());
        assert!(harness.get_by_label(CHECK).accesskit_node().is_busy());
        activate(&mut harness, CHECK);
        assert!(harness.state_mut().shell.take_panel_usage().is_none());
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::OcrSaved {
                ticket: save.ticket(),
                result,
            });
        harness.run();
        assert!(harness.query_by_label(TOTAL).is_none());
        harness.get_by_label("Files may have changed. Check the sizes again.");
        assert!(harness.state_mut().shell.take_panel_usage().is_none());
        activate(&mut harness, CHECK);
        assert!(harness.state_mut().shell.take_panel_usage().is_some());
        harness.state_mut().shell.receive(inventory());
        harness.run();
        harness.get_by_label(TOTAL);
        assert!(harness.state().commands.is_empty());
    }
    Ok(())
}

#[test]
fn a_running_size_check_keeps_the_save_request_out_of_the_worker() -> Result<(), String> {
    let catalogue = Catalogue::english().map_err(|error| error.to_string())?;
    let mut harness = comparison()?;
    let preview = request(&mut harness)?;
    harness.state_mut().shell.receive(preview);
    open_diagnostics(&mut harness, &catalogue);
    activate(&mut harness, CHECK);
    assert!(harness.state_mut().shell.take_panel_usage().is_some());
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    harness.state_mut().shell.receive(inventory());
    harness.run();
    activate(&mut harness, SAVE);
    assert!(harness.state_mut().shell.take_ocr_save().is_some());
    Ok(())
}
