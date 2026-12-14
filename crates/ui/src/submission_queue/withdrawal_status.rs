// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Persistent withdrawal outcomes from the latest matching durable operation.

use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::accesskit::Live;
use tallyline_egui::symbols::{self, Symbol};
use tallyline_submission::api::model::{
    SubmissionJob, SubmissionWithdrawal, VerifiedUexReport, WithdrawalFailure, WithdrawalOutcome,
};

fn failure(reason: WithdrawalFailure) -> (Message, Symbol, &'static str) {
    let critical = |message| (message, symbols::ALERT_CIRCLE, "critical-fg");
    let uncertain = |message| (message, symbols::QUESTION_MARK, "caution-fg");
    match reason {
        WithdrawalFailure::Unavailable => critical(Message::QueueWithdrawalUnavailable),
        WithdrawalFailure::AppToken => critical(Message::QueueWithdrawalAppToken),
        WithdrawalFailure::CheckAccount => critical(Message::QueueWithdrawalCheckAccount),
        WithdrawalFailure::UpdateRequired(_) => critical(Message::QueueWithdrawalUpdateRequired),
        WithdrawalFailure::AcceptanceClosed => critical(Message::QueueWithdrawalAcceptanceClosed),
        WithdrawalFailure::DailyQuota => critical(Message::QueueWithdrawalDailyQuota),
        WithdrawalFailure::RateLimited => critical(Message::QueueWithdrawalRateLimited),
        WithdrawalFailure::ApiChanged => critical(Message::QueueWithdrawalApiChanged),
        WithdrawalFailure::InvalidResponse => uncertain(Message::QueueWithdrawalInvalidResponse),
        WithdrawalFailure::NotFound => uncertain(Message::QueueWithdrawalNotFound),
        WithdrawalFailure::Consolidated => (
            Message::QueueWithdrawalConsolidated,
            symbols::ARROWS_JOIN,
            "text-secondary",
        ),
        WithdrawalFailure::Uncertain => uncertain(Message::QueueWithdrawalUncertain),
        WithdrawalFailure::Interrupted => uncertain(Message::QueueWithdrawalInterrupted),
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    job: &SubmissionJob,
    receipt: &VerifiedUexReport,
    history: &SubmissionWithdrawal,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) {
    let Some(operation) = history
        .operations()
        .iter()
        .rev()
        .find(|entry| entry.claim().receipt() == receipt && entry.claim().matches_job(job))
    else {
        return;
    };
    let (message, symbol, tone) = match operation.outcome() {
        None => (Message::QueueWithdrawing, symbols::CLOCK_DOWN, "info-fg"),
        Some(WithdrawalOutcome::Succeeded(_)) => {
            (Message::QueueWithdrawn, symbols::FILE_MINUS, "neutral-fg")
        }
        Some(WithdrawalOutcome::Failed(reason)) => self::failure(*reason),
    };
    let row = receipt.row();
    let text = catalogue.queue_row(message, job.id(), row);
    let id = ui.make_persistent_id(("withdrawal-status", job.id().0, row.0));
    ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
        let response = crate::status_line::show(ui, &text, symbol, tone, theme);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
    });
}
