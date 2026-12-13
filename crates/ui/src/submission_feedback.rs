// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed actionable release feedback without formatting source or remote values.

use crate::api::Catalogue;
use crate::api::model::SubmissionFeedback;
use crate::catalogue::Message;
use tallyline_reporting::api::model::{NumericBlock, ReleaseBlockReason, Report, RowId};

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
                if let (Some(report), Some(id)) = (report, row) {
                    if let Some(row) = report.rows().iter().find(|row| row.id() == id) {
                        ui.label(catalogue.blocked_row(id, row.commodity(), reason));
                    } else {
                        ui.label(catalogue.label(Message::ReleaseChanged));
                    }
                } else {
                    ui.label(reason);
                }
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

fn block_message(block: ReleaseBlockReason) -> (Message, Option<RowId>) {
    match block {
        ReleaseBlockReason::StaleReview | ReleaseBlockReason::InvalidState => {
            (Message::ReleaseChanged, None)
        }
        ReleaseBlockReason::Numeric(NumericBlock::NoEnteredRows) => (Message::ReleaseNumeric, None),
        ReleaseBlockReason::Numeric(
            NumericBlock::MissingValue(field) | NumericBlock::NeedsConfirmation(field),
        ) => (Message::ReleaseNumeric, Some(field.row())),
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
