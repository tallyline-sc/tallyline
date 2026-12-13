// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Persistent status summary and actionable notices.

use egui::accesskit::Live;

use crate::api::model::SettingsCommand;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_egui::TypeStyle;
use tallyline_submission::api::model::SubmissionServiceCause;

pub(crate) fn summary(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.horizontal_wrapped(|ui| {
        ui.label(TypeStyle::UI_SMALL.text(format!(
            "{} {}",
            catalogue.label(Message::QueueCount),
            state.submission_jobs().len()
        )));
        queue_summary(ui, state, catalogue);
        crate::reference_views::show_reference_summary(ui, state, catalogue);
        crate::reference_views::show_reference_age(ui, state, catalogue);
        if !state.ready() && state.notice().is_none() {
            ui.label(catalogue.label(Message::StatusStarting));
        }
        if state.busy() {
            ui.label(catalogue.label(Message::StatusSaving));
        }
    });
    crate::staff_notice::summary(ui, state, catalogue);
    if ui.min_rect().bottom() > ui.clip_rect().bottom() {
        ui.ctx().request_discard("Status bar needs another line");
    }
}

fn queue_summary(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let queue = &state.submission.queue;
    let summary = queue.summary();
    let mut action = if summary.review > 0 {
        Some(format!(
            "{}: {}",
            catalogue.label(Message::QueueSummaryReview),
            summary.review
        ))
    } else if summary.held > 0 {
        Some(format!(
            "{}: {}",
            catalogue.label(Message::QueueHeld),
            summary.held
        ))
    } else {
        None
    };
    for (cause, key) in [
        (
            SubmissionServiceCause::AccountPause,
            Message::QueueSummaryAccount,
        ),
        (SubmissionServiceCause::ApiChanged, Message::QueueSummaryApi),
        (
            SubmissionServiceCause::DailyQuota,
            Message::QueueSummaryQuota,
        ),
    ] {
        if queue.service_blocked(cause) {
            if action.is_none() {
                action = Some(catalogue.label(key).to_owned());
            } else {
                ui.add(egui::Label::new(TypeStyle::UI_SMALL.text(catalogue.label(key))).extend());
            }
        }
    }
    if let Some(label) = action
        && ui.button(tallyline_egui::button_text(label)).clicked()
    {
        state.show_submission_queue();
    }
    if let Some(until) = summary.cooldown {
        ui.add(
            egui::Label::new(TypeStyle::UI_SMALL.text(format!(
                "{} {}",
                catalogue.label(Message::QueueSummaryCooldown),
                crate::attachment_views::format_time(until, catalogue)
            )))
            .extend(),
        );
    }
}

pub(crate) fn notices(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("shell-notices")
        .max_height(ui.available_height() * crate::shell_metrics::NOTICE_HEIGHT_FRACTION)
        .show(ui, |ui| {
            crate::api::show_submission_account_choice(ui, state, catalogue);
            for job in state.submission.queue.unknown_notices() {
                let id = ui.make_persistent_id(("unknown-delivery", job.0));
                ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                    let notice = ui.label(catalogue.queue_job(Message::QueueUnknownNotice, job));
                    ui.ctx()
                        .accesskit_node_builder(notice.id, |node| node.set_live(Live::Polite));
                });
            }
            if let Some(feedback) = &state.submission.background_feedback {
                ui.label(catalogue.label(Message::QueueActionRequired));
                crate::submission_feedback::show(ui, feedback, None, catalogue);
            }
            commands.extend(crate::updates::notice(ui, state, catalogue));
            if let Some(notice) = state.notice() {
                ui.label(catalogue.label(Message::StatusActionRequired));
                let message = ui.label(notice.text(catalogue).as_ref());
                ui.ctx().accesskit_node_builder(message.id, |node| {
                    node.set_live(Live::Polite);
                });
            }
            egui::CollapsingHeader::new(catalogue.label(Message::ShellReferenceDetails))
                .id_salt(Message::ShellReferenceDetails)
                .show(ui, |ui| {
                    crate::reference_views::show_reference_details(ui, state, catalogue);
                });
            crate::reference_views::show_reference_warnings(ui, state, catalogue);
        });
    ui.separator();
    commands
}
