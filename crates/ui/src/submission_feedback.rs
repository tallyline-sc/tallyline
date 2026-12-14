// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed actionable release feedback without formatting source or remote values.

use crate::api::Catalogue;
use crate::api::model::SubmissionFeedback;
use crate::catalogue::Message;
use egui::accesskit::Live;
use tallyline_reporting::api::model::{
    NumericBlock, ReleaseBlockReason, Report, ReviewField, RowId,
};

pub(crate) fn show(
    ui: &mut egui::Ui,
    feedback: &SubmissionFeedback,
    report: Option<&Report>,
    catalogue: &Catalogue,
) {
    match feedback {
        SubmissionFeedback::Split => {
            ui.label(catalogue.label(Message::QueueSplitResult));
        }
        SubmissionFeedback::Blocked(blocks) => {
            for block in blocks {
                let (message, row) = block_message(*block);
                let reason = catalogue.label(message);
                let label = match (report, row) {
                    (Some(report), Some(id)) => {
                        if let Some(row) = report.rows().iter().find(|row| row.id() == id) {
                            ui.label(catalogue.blocked_row(id, row.commodity(), reason))
                        } else {
                            ui.label(catalogue.label(Message::ReleaseChanged))
                        }
                    }
                    _ => ui.label(reason),
                };
                ui.ctx().accesskit_node_builder(label.id, |node| {
                    node.set_live(Live::Polite);
                });
            }
        }
        SubmissionFeedback::Changed => {
            ui.label(catalogue.label(Message::ReleaseChanged));
        }
        SubmissionFeedback::Refused(_) => {
            ui.label(catalogue.label(Message::QueueCannotCancel));
        }
        SubmissionFeedback::Unavailable => {
            ui.label(catalogue.label(Message::QueueUnavailable));
        }
        SubmissionFeedback::AttachmentUnavailable => {
            ui.label(catalogue.label(Message::ReleaseWorkingCopy));
        }
        SubmissionFeedback::Returned(reason) => {
            ui.label(catalogue.label(crate::submission_queue::review_reason_key(*reason)));
        }
        SubmissionFeedback::Held(reason) => {
            use tallyline_submission::api::model::SendHoldReason;
            let key = match reason {
                SendHoldReason::AccountUnavailable => Message::ReleaseAccount,
                SendHoldReason::AccountChanged => Message::ReleaseChanged,
                SendHoldReason::ReferenceUnavailable => Message::ReleaseReference,
                SendHoldReason::AcceptanceClosed => Message::ReleaseAcceptance,
            };
            ui.label(catalogue.label(key));
        }
    }
}

fn numeric_message(block: NumericBlock) -> (Message, Option<RowId>) {
    match block {
        NumericBlock::NoEnteredRows => (Message::ReleaseNoEnteredRows, None),
        NumericBlock::MissingValue(field) => {
            let message = match field {
                ReviewField::Price(_) => Message::ReleaseMissingPrice,
                ReviewField::Stock(_) => Message::ReleaseMissingStock,
                ReviewField::Status(_) => Message::ReleaseMissingStatus,
            };
            (message, Some(field.row()))
        }
        NumericBlock::NeedsConfirmation(field) => {
            let message = match field {
                ReviewField::Price(_) => Message::ReleaseConfirmPrice,
                ReviewField::Stock(_) => Message::ReleaseConfirmStock,
                ReviewField::Status(_) => Message::ReleaseConfirmStatus,
            };
            (message, Some(field.row()))
        }
    }
}

fn block_message(block: ReleaseBlockReason) -> (Message, Option<RowId>) {
    match block {
        ReleaseBlockReason::StaleReview | ReleaseBlockReason::InvalidState => {
            (Message::ReleaseChanged, None)
        }
        ReleaseBlockReason::Numeric(block) => numeric_message(block),
        ReleaseBlockReason::TooManyRows => (Message::ReleaseRows, None),
        ReleaseBlockReason::ReferenceMismatch
        | ReleaseBlockReason::AssessmentUnavailable
        | ReleaseBlockReason::UnknownTerminal
        | ReleaseBlockReason::StatusVocabularyUnavailable => (Message::ReleaseReference, None),
        ReleaseBlockReason::UnknownCommodity(row) | ReleaseBlockReason::UnknownStatus(row) => {
            (Message::ReleaseReference, Some(row))
        }
        ReleaseBlockReason::UnsupportedStock(row) => (Message::ReleaseStock, Some(row)),
        ReleaseBlockReason::AccountUnavailable => (Message::ReleaseAccount, None),
        ReleaseBlockReason::ScreenshotPolicyUnavailable => (Message::ReleasePolicy, None),
        ReleaseBlockReason::ImageRequired => (Message::QueueScreenshotRequired, None),
        ReleaseBlockReason::PreviewUnconfirmed => (Message::ReleasePreview, None),
        ReleaseBlockReason::ObservationTimeUncertain => (Message::ReleaseTime, None),
        ReleaseBlockReason::WorkingCopyUnavailable => (Message::ReleaseWorkingCopy, None),
        ReleaseBlockReason::GameVersionUnavailable => (Message::ReleaseVersion, None),
        ReleaseBlockReason::VersionHistoryUnavailable => (Message::ReleaseVersionHistory, None),
        ReleaseBlockReason::GameVersionChanged => (Message::QueueVersionChanged, None),
        ReleaseBlockReason::ObservationAgeUnconfirmed => (Message::QueueAgeUnconfirmed, None),
        ReleaseBlockReason::ObservationTooOld => (Message::QueueObservationTooOld, None),
        ReleaseBlockReason::ObservationInFuture => (Message::QueueObservationInFuture, None),
        ReleaseBlockReason::EnvironmentUnconfirmed => (Message::ReleaseEnvironment, None),
        ReleaseBlockReason::ObservationHistoryUnavailable => (Message::ReleaseHistory, None),
        ReleaseBlockReason::NewerObservationSent { row, .. } => (Message::ReleaseNewer, Some(row)),
        ReleaseBlockReason::ResolvedDuplicateOrigin { .. } => {
            (Message::ReleaseResolvedDuplicateOrigin, None)
        }
        ReleaseBlockReason::UnresolvedNewerObservation { row, .. } => {
            (Message::ReleaseUnknownNewer, Some(row))
        }
        ReleaseBlockReason::StaleObservationDecision(row) => (Message::ReleaseChanged, Some(row)),
    }
}
