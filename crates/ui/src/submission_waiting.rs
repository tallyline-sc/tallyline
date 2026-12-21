// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plain per-job waits with absolute cooldown and context-check times.

use crate::api::Catalogue;
use crate::catalogue::Message;
use tallyline_submission::api::model::{SendHoldReason, SubmissionWait, SubmissionWaitReason};

pub(crate) fn show(ui: &mut egui::Ui, wait: &SubmissionWait, catalogue: &Catalogue) {
    let key = match wait.reason {
        SubmissionWaitReason::AccountUnavailable => Message::QueueWaitAccount,
        SubmissionWaitReason::AccountChanged => Message::QueueWaitAccountChanged,
        SubmissionWaitReason::InFlight => Message::QueueWaitInflight,
        SubmissionWaitReason::CooldownUntil(until) => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueWaitCooldown),
                crate::attachment_views::format_time(until, catalogue)
            ));
            return;
        }
        SubmissionWaitReason::EarlierObservationPending => Message::QueueWaitEarlier,
        SubmissionWaitReason::RowBudget => Message::QueueWaitBudget,
        SubmissionWaitReason::Context(SendHoldReason::AccountUnavailable) => {
            Message::QueueWaitAccount
        }
        SubmissionWaitReason::Context(SendHoldReason::AccountChanged) => {
            Message::QueueWaitAccountChanged
        }
        SubmissionWaitReason::Context(SendHoldReason::ReferenceUnavailable) => {
            Message::ReleaseReference
        }
        SubmissionWaitReason::Context(SendHoldReason::AcceptanceClosed) => {
            Message::ReleaseAcceptance
        }
        SubmissionWaitReason::NewerObservationReview => Message::ReleaseNewer,
        SubmissionWaitReason::UnresolvedNewerObservation => Message::ReleaseUnknownNewer,
        SubmissionWaitReason::Unavailable => Message::QueueUnavailable,
    };
    ui.label(catalogue.label(key));
    if let Some(next) = wait.next_check {
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::QueueNextCheck),
            crate::attachment_views::format_time(next, catalogue)
        ));
    }
}
