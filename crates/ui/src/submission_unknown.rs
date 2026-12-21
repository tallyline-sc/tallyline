// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit unknown-resolution controls and user-decision provenance.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::resolution_queue_action::ResolutionQueueAction;
use egui::{Button, Ui};
use tallyline_submission::api::model::{
    JobPhase, ReceiptDecision, SubmissionJob, SubmissionResolutionAction, SubmissionResult,
};

pub(crate) fn show(
    ui: &mut Ui,
    job: &SubmissionJob,
    history: &[SubmissionJob],
    catalogue: &Catalogue,
    enabled: bool,
    copy_available: bool,
) -> Option<ResolutionQueueAction> {
    if job.phase() != JobPhase::OutcomeUnknown {
        return None;
    }
    crate::unknown_attempt::show(ui, job, catalogue);
    if let Some(decision) = job.unknown_decision() {
        ui.label(catalogue.label(match decision {
            ReceiptDecision::Received => Message::QueueUnknownReceived,
            ReceiptDecision::NotReceived => Message::QueueUnknownNotReceived,
        }));
    }
    let verified = job.verified_row_receipts().count();
    if verified > 0 {
        ui.label(catalogue.label(if verified == job.request().rows().len() {
            Message::QueueUnknownVerifiedFull
        } else {
            Message::QueueUnknownPartial
        }));
        for receipt in job.verified_row_receipts() {
            ui.label(format!(
                "{} {} · {} {} · {}",
                catalogue.label(Message::QueueVerifiedRow),
                receipt.row().0,
                catalogue.label(Message::QueueUexReport),
                receipt.id(),
                crate::attachment_views::format_time(receipt.date_added(), catalogue)
            ));
        }
    }
    if verified == 0 {
        ui.label(catalogue.label(Message::QueueUnknownWithdrawalUnavailable));
    }
    for action in job.resolution_actions() {
        if let SubmissionResolutionAction::Duplicated { report, .. } = action {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueUnknownNewDraft),
                report.0
            ));
        }
    }
    for candidate in history {
        if matches!(candidate.result().map(SubmissionResult::final_result), Some(SubmissionResult::DuplicateEvidence(previous)) if *previous == job.id())
        {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueUnknownDuplicateEvidence),
                candidate.id().0
            ));
        }
    }
    for (key, action) in [
        (
            Message::QueueMarkReceived,
            ResolutionQueueAction::Decide(ReceiptDecision::Received),
        ),
        (
            Message::QueueMarkNotReceived,
            ResolutionQueueAction::Decide(ReceiptDecision::NotReceived),
        ),
        (
            Message::QueueCheckUnknown,
            ResolutionQueueAction::CheckReceipt,
        ),
        (
            Message::QueueDuplicateUnknown,
            ResolutionQueueAction::DuplicateAsDraft,
        ),
    ] {
        if action.eligible(job, copy_available)
            && ui
                .add_enabled(
                    enabled,
                    Button::new(tallyline_egui::button_text(format!(
                        "{} {}",
                        catalogue.label(key),
                        job.id().0
                    ))),
                )
                .clicked()
        {
            return Some(action);
        }
    }
    None
}
