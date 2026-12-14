// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-row delivery evidence and explicit immutable resolution intent.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::resolution_queue_action::ResolutionQueueAction;
use egui::{Button, Checkbox, Ui, UiBuilder};
use std::collections::BTreeMap;
use tallyline_shared_kernel::api::model::RowId;
use tallyline_submission::api::model::{
    JobId, JobPhase, ReceiptDecision, RowFailureKind, SubmissionJob, SubmissionResolutionAction,
    SubmissionRowResult,
};

#[derive(Default)]
pub(crate) struct CopySelection(BTreeMap<JobId, Vec<RowId>>);

impl CopySelection {
    pub(crate) fn clear(&mut self, job: JobId) {
        self.0.remove(&job);
    }

    fn checkbox(
        &mut self,
        ui: &mut Ui,
        job: &SubmissionJob,
        row: RowId,
        label: String,
        enabled: bool,
    ) {
        let mut checked = self
            .0
            .get(&job.id())
            .is_some_and(|rows| rows.contains(&row));
        let identity = ui.make_persistent_id(("partial-copy", job.revision(), row.0));
        let response = ui
            .scope_builder(UiBuilder::new().scope_id(identity), |ui| {
                ui.add_enabled(enabled, Checkbox::new(&mut checked, label))
            })
            .inner;
        crate::control_focus::reveal(ui, &response);
        if response.changed() {
            if checked {
                self.0.entry(job.id()).or_default().push(row);
            } else if let Some(rows) = self.0.get_mut(&job.id()) {
                rows.retain(|chosen| *chosen != row);
            }
        }
    }
}

pub(crate) fn show(
    ui: &mut Ui,
    job: &SubmissionJob,
    catalogue: &Catalogue,
    enabled: bool,
    copy_available: bool,
    selection: &mut CopySelection,
) -> Option<ResolutionQueueAction> {
    if job.phase() != JobPhase::PartiallyAccepted {
        return None;
    }
    crate::unknown_attempt::show(ui, job, catalogue);
    let eligible = job.partial_copy_rows().filter(|_| copy_available);
    let mut selected = None;
    for row in job.request().rows() {
        let Some(result) = job.row_result(row.id()) else {
            continue;
        };
        let outcome = match result {
            SubmissionRowResult::Accepted(proof) => format!(
                "{} · {} {} · {}",
                catalogue.label(Message::QueueRowAccepted),
                catalogue.label(Message::QueueUexReport),
                proof.id(),
                crate::attachment_views::format_time(proof.date_added(), catalogue)
            ),
            SubmissionRowResult::AcceptedUnmapped => catalogue
                .label(Message::QueueRowAcceptedUnmapped)
                .to_owned(),
            SubmissionRowResult::ReceivedByUser => {
                catalogue.label(Message::QueueRowReceivedUser).to_owned()
            }
            SubmissionRowResult::NotReceivedByUser => {
                catalogue.label(Message::QueueRowNotReceivedUser).to_owned()
            }
            SubmissionRowResult::Unmapped => catalogue.label(Message::QueueRowUnmapped).to_owned(),
            SubmissionRowResult::NotSent => catalogue.label(Message::QueueRowNotSent).to_owned(),
            SubmissionRowResult::Rejected(code) => format!(
                "{} · {}",
                catalogue.label(if code.row_failure() == RowFailureKind::Database {
                    Message::QueueRowNotStored
                } else {
                    Message::QueueRowRejected
                }),
                code.as_str()
            ),
        };
        ui.label(format!(
            "{} {} · {} {} · {}",
            catalogue.label(Message::QueueRow),
            row.id().0,
            catalogue.label(Message::QueueCommodity),
            row.commodity().0,
            outcome
        ));
        if eligible.is_some() && result.is_not_accepted() {
            let label = catalogue.queue_row(Message::QueueSelectRow, job.id(), row.id());
            selection.checkbox(ui, job, row.id(), label, enabled);
        }
        for (key, decision) in [
            (Message::QueueMarkRowReceived, ReceiptDecision::Received),
            (
                Message::QueueMarkRowNotReceived,
                ReceiptDecision::NotReceived,
            ),
        ] {
            let action = ResolutionQueueAction::DecideRow {
                row: row.id(),
                decision,
            };
            if action.eligible(job, copy_available)
                && action_button(
                    ui,
                    enabled,
                    format!(
                        "{} {} {} {}",
                        catalogue.label(Message::QueueMarkRow),
                        row.id().0,
                        catalogue.label(key),
                        job.id().0
                    ),
                )
            {
                selected = Some(action);
            }
        }
    }
    if ResolutionQueueAction::CheckReceipt.eligible(job, copy_available)
        && action_button(
            ui,
            enabled,
            format!(
                "{} {}",
                catalogue.label(Message::QueueCheckUnknown),
                job.id().0
            ),
        )
    {
        selected = Some(ResolutionQueueAction::CheckReceipt);
    }
    if let Some(eligible) = eligible {
        let chosen = selection.0.get(&job.id()).map_or(&[][..], Vec::as_slice);
        if action_button(
            ui,
            enabled && !chosen.is_empty(),
            catalogue.queue_job(Message::QueueCopyPartial, job.id()),
        ) {
            let rows = eligible.filter(|row| chosen.contains(row)).collect();
            selected = Some(ResolutionQueueAction::DuplicateSelected(rows));
        }
    }
    for action in job.resolution_actions() {
        if let SubmissionResolutionAction::RowDecision { row, decision, at } = action {
            ui.label(format!(
                "{} {} · {} {}",
                catalogue.label(Message::QueueRow),
                row.0,
                catalogue.label(Message::QueueRowDecision),
                catalogue.label(match decision {
                    ReceiptDecision::Received => Message::QueueRowDecisionReceived,
                    ReceiptDecision::NotReceived => Message::QueueRowDecisionNotReceived,
                })
            ));
            ui.label(crate::attachment_views::format_time(*at, catalogue));
        }
        if let SubmissionResolutionAction::RowsDuplicated { report, rows, .. }
        | SubmissionResolutionAction::SelectionDuplicated { report, rows, .. } = action
        {
            ui.label(format!(
                "{} {} · {} {}",
                catalogue.label(Message::QueuePartialCopied),
                report.0,
                rows.len(),
                catalogue.label(Message::QueueRows)
            ));
            for row in rows {
                ui.label(catalogue.queue_row(Message::QueueCopiedRow, job.id(), *row));
            }
        }
    }
    selected
}

fn action_button(ui: &mut Ui, enabled: bool, label: String) -> bool {
    let identity = ui.make_persistent_id(&label);
    let response = ui
        .scope_builder(UiBuilder::new().scope_id(identity), |ui| {
            ui.add_enabled(enabled, Button::new(tallyline_egui::button_text(label)))
        })
        .inner;
    crate::control_focus::reveal(ui, &response);
    response.clicked()
}
