// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed actionable release feedback without formatting source or remote values.

use crate::api::Catalogue;
use crate::api::model::SubmissionFeedback;
use crate::catalogue::Message;
use tallyline_reporting::api::model::ReleaseBlockReason;

pub(crate) fn show(ui: &mut egui::Ui, feedback: &SubmissionFeedback, catalogue: &Catalogue) {
    match feedback {
        SubmissionFeedback::Split => {
            ui.label(catalogue.label(Message::QueueSplitResult));
        }
        SubmissionFeedback::Blocked(blocks) => {
            for block in blocks {
                ui.label(catalogue.label(block_key(*block)));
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
fn block_key(block: ReleaseBlockReason) -> Message {
    match block {
        ReleaseBlockReason::StaleReview | ReleaseBlockReason::InvalidState => {
            Message::ReleaseChanged
        }
        ReleaseBlockReason::Numeric(_) => Message::ReleaseNumeric,
        ReleaseBlockReason::TooManyRows => Message::ReleaseRows,
        ReleaseBlockReason::ReferenceMismatch
        | ReleaseBlockReason::AssessmentUnavailable
        | ReleaseBlockReason::UnknownTerminal
        | ReleaseBlockReason::UnknownCommodity(_)
        | ReleaseBlockReason::StatusVocabularyUnavailable
        | ReleaseBlockReason::UnknownStatus(_) => Message::ReleaseReference,
        ReleaseBlockReason::UnsupportedStock(_) => Message::ReleaseStock,
        ReleaseBlockReason::AccountUnavailable => Message::ReleaseAccount,
        ReleaseBlockReason::ScreenshotPolicyUnavailable => Message::ReleasePolicy,
        ReleaseBlockReason::ImageRequired => Message::QueueScreenshotRequired,
        ReleaseBlockReason::PreviewUnconfirmed => Message::ReleasePreview,
        ReleaseBlockReason::ObservationTimeUncertain => Message::ReleaseTime,
        ReleaseBlockReason::WorkingCopyUnavailable => Message::ReleaseWorkingCopy,
        ReleaseBlockReason::GameVersionUnavailable => Message::ReleaseVersion,
        ReleaseBlockReason::VersionHistoryUnavailable => Message::ReleaseVersionHistory,
        ReleaseBlockReason::GameVersionChanged => Message::QueueVersionChanged,
        ReleaseBlockReason::ObservationAgeUnconfirmed => Message::QueueAgeUnconfirmed,
        ReleaseBlockReason::ObservationTooOld => Message::QueueObservationTooOld,
        ReleaseBlockReason::ObservationInFuture => Message::QueueObservationInFuture,
        ReleaseBlockReason::EnvironmentUnconfirmed => Message::ReleaseEnvironment,
        ReleaseBlockReason::ObservationHistoryUnavailable => Message::ReleaseHistory,
        ReleaseBlockReason::NewerObservationSent { .. } => Message::ReleaseNewer,
        ReleaseBlockReason::ResolvedDuplicateOrigin { .. } => {
            Message::ReleaseResolvedDuplicateOrigin
        }
        ReleaseBlockReason::UnresolvedNewerObservation { .. } => Message::ReleaseUnknownNewer,
        ReleaseBlockReason::StaleObservationDecision(_) => Message::ReleaseChanged,
    }
}
