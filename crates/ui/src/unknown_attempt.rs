// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive inspection of the immutable target, values and attempted observation date.

use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::{CollapsingHeader, Ui};
use tallyline_shared_kernel::api::model::{TradeSide, UexEnvironment};
use tallyline_submission::api::model::{SubmissionJob, SubmissionResolutionAction};

pub(crate) fn show(ui: &mut Ui, job: &SubmissionJob, catalogue: &Catalogue) {
    let details = CollapsingHeader::new(catalogue.label(Message::QueueUnknownDetails))
        .id_salt(Message::QueueUnknownDetails)
        .show(ui, |ui| {
            let header = job.request().header();
            let target = match header.environment {
                UexEnvironment::Live => Message::ReferenceUexLive,
                UexEnvironment::Ptu => Message::ReferenceUexPtu,
            };
            let side = match header.side {
                TradeSide::Buy => Message::ManualBuy,
                TradeSide::Sell => Message::ManualSell,
            };
            ui.label(format!(
                "{} {} · {} · {} · {}",
                catalogue.label(Message::QueueTerminal),
                header.terminal.0,
                catalogue.label(target),
                catalogue.label(side),
                header.game_version
            ));
            for row in job.request().rows() {
                ui.label(format!(
                    "{} {} · {} aUEC/SCU · {} SCU · {} {}",
                    catalogue.label(Message::QueueCommodity),
                    row.commodity().0,
                    crate::number_text::price(row.price(), catalogue),
                    crate::number_text::quantity(row.stock(), catalogue),
                    catalogue.label(Message::QueueRowStatus),
                    row.status()
                ));
            }
            if let Some(attempt) = job.attempts().last() {
                ui.label(format!(
                    "{} {}",
                    catalogue.label(Message::QueueAttemptDate),
                    crate::attachment_views::format_time(attempt.date_added(), catalogue)
                ));
                ui.label(format!(
                    "{} {}",
                    catalogue.label(Message::QueueAttemptStarted),
                    crate::attachment_views::format_time(attempt.started_at(), catalogue)
                ));
                if let Some(ended) = attempt.ended_at() {
                    ui.label(format!(
                        "{} {}",
                        catalogue.label(Message::QueueAttemptEnded),
                        crate::attachment_views::format_time(ended, catalogue)
                    ));
                }
            }
            for action in job.resolution_actions() {
                if let SubmissionResolutionAction::Decision { at, .. } = action {
                    ui.label(format!(
                        "{} {}",
                        catalogue.label(Message::QueueDecisionRecorded),
                        crate::attachment_views::format_time(*at, catalogue)
                    ));
                }
            }
        });
    crate::control_focus::reveal(ui, &details.header_response);
}
