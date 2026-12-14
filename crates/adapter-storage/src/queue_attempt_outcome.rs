// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable classifications of individual submission attempts.

use crate::queue_client_version::ClientVersionDocument;
use serde::{Deserialize, Serialize};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{AttemptOutcome, NotProcessed, SubmissionReturnReason};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OutcomeDocument {
    OutcomeCheckRequired,
    Rejected,
    ProductionSucceeded,
    Unknown,
    DryRunSucceeded,
    Partial,
    AppToken,
    UpdateRequired,
    VersionLockedOut(Option<ClientVersionDocument>),
    KeyChecked,
    Reauthenticate,
    KeyCheckUnavailable,
    AcceptanceClosed,
    DuplicateCooldown,
    ApiChanged,
    ConnectFailure,
    ServiceUnavailable,
    RateLimited,
    RowBudget,
    ImageUpload,
    ImageStorage,
    DailyQuota,
    DailyQuotaUntil(u64, Option<u64>),

    ScreenshotRequired,
    InvalidObservationTime,
    PreflightChanged,
    PossiblyAlreadyReceived,
    MaxRowsExceeded,
    TerminalNotFound,
    InvalidScreenshot,
    ScreenshotTooLarge,
}

impl From<AttemptOutcome> for OutcomeDocument {
    fn from(value: AttemptOutcome) -> Self {
        match value {
            AttemptOutcome::ProductionSucceeded => Self::ProductionSucceeded,
            AttemptOutcome::Returned(SubmissionReturnReason::PreflightChanged) => {
                Self::PreflightChanged
            }
            AttemptOutcome::Returned(SubmissionReturnReason::MaxRowsExceeded) => {
                Self::MaxRowsExceeded
            }
            AttemptOutcome::Returned(SubmissionReturnReason::TerminalNotFound) => {
                Self::TerminalNotFound
            }
            AttemptOutcome::Returned(SubmissionReturnReason::InvalidScreenshot) => {
                Self::InvalidScreenshot
            }
            AttemptOutcome::Returned(SubmissionReturnReason::ScreenshotTooLarge) => {
                Self::ScreenshotTooLarge
            }
            AttemptOutcome::OutcomeCheckRequired => Self::OutcomeCheckRequired,
            AttemptOutcome::NotProcessed(NotProcessed::RateLimited) => Self::RateLimited,
            AttemptOutcome::NotProcessed(NotProcessed::RowBudget) => Self::RowBudget,
            AttemptOutcome::NotProcessed(NotProcessed::ImageUpload) => Self::ImageUpload,
            AttemptOutcome::NotProcessed(NotProcessed::ImageStorage) => Self::ImageStorage,
            AttemptOutcome::NotProcessed(NotProcessed::DailyQuota) => Self::DailyQuota,
            AttemptOutcome::NotProcessed(NotProcessed::DailyQuotaUntil(at)) => {
                Self::DailyQuotaUntil(
                    at.reset().seconds(),
                    at.observed_at().map(|at| at.seconds()),
                )
            }
            AttemptOutcome::Held(
                tallyline_submission::api::model::SubmissionHoldReason::Cooldown,
            ) => Self::DuplicateCooldown,
            AttemptOutcome::Returned(SubmissionReturnReason::PossiblyAlreadyReceived) => {
                Self::PossiblyAlreadyReceived
            }
            AttemptOutcome::Unknown => Self::Unknown,
            AttemptOutcome::Rejected => Self::Rejected,
            AttemptOutcome::VersionLockedOut(version) => {
                Self::VersionLockedOut(version.map(ClientVersionDocument))
            }
            AttemptOutcome::Paused(reason) => match reason {
                tallyline_submission::api::model::SubmissionPauseReason::AppToken => Self::AppToken,
                tallyline_submission::api::model::SubmissionPauseReason::UpdateRequired => {
                    Self::UpdateRequired
                }
                tallyline_submission::api::model::SubmissionPauseReason::KeyChecked => {
                    Self::KeyChecked
                }
                tallyline_submission::api::model::SubmissionPauseReason::Reauthenticate => {
                    Self::Reauthenticate
                }
                tallyline_submission::api::model::SubmissionPauseReason::KeyCheckUnavailable => {
                    Self::KeyCheckUnavailable
                }
            },
            AttemptOutcome::Held(
                tallyline_submission::api::model::SubmissionHoldReason::AcceptanceClosed,
            ) => Self::AcceptanceClosed,
            AttemptOutcome::Held(
                tallyline_submission::api::model::SubmissionHoldReason::ApiChanged,
            ) => Self::ApiChanged,
            AttemptOutcome::DryRunSucceeded => Self::DryRunSucceeded,
            AttemptOutcome::Partial => Self::Partial,
            AttemptOutcome::NotProcessed(NotProcessed::ConnectFailure) => Self::ConnectFailure,
            AttemptOutcome::NotProcessed(NotProcessed::ServiceUnavailable) => {
                Self::ServiceUnavailable
            }
            AttemptOutcome::Returned(SubmissionReturnReason::ScreenshotRequired) => {
                Self::ScreenshotRequired
            }
            AttemptOutcome::Returned(SubmissionReturnReason::InvalidObservationTime) => {
                Self::InvalidObservationTime
            }
        }
    }
}
impl From<OutcomeDocument> for AttemptOutcome {
    fn from(value: OutcomeDocument) -> Self {
        match value {
            OutcomeDocument::VersionLockedOut(version) => {
                Self::VersionLockedOut(version.map(|version| version.0))
            }
            OutcomeDocument::ProductionSucceeded => Self::ProductionSucceeded,
            OutcomeDocument::PreflightChanged => {
                Self::Returned(SubmissionReturnReason::PreflightChanged)
            }
            OutcomeDocument::KeyChecked => {
                Self::Paused(tallyline_submission::api::model::SubmissionPauseReason::KeyChecked)
            }
            OutcomeDocument::Reauthenticate => Self::Paused(
                tallyline_submission::api::model::SubmissionPauseReason::Reauthenticate,
            ),
            OutcomeDocument::KeyCheckUnavailable => Self::Paused(
                tallyline_submission::api::model::SubmissionPauseReason::KeyCheckUnavailable,
            ),
            OutcomeDocument::MaxRowsExceeded => {
                Self::Returned(SubmissionReturnReason::MaxRowsExceeded)
            }
            OutcomeDocument::TerminalNotFound => {
                Self::Returned(SubmissionReturnReason::TerminalNotFound)
            }
            OutcomeDocument::InvalidScreenshot => {
                Self::Returned(SubmissionReturnReason::InvalidScreenshot)
            }
            OutcomeDocument::ScreenshotTooLarge => {
                Self::Returned(SubmissionReturnReason::ScreenshotTooLarge)
            }
            OutcomeDocument::OutcomeCheckRequired => Self::OutcomeCheckRequired,
            OutcomeDocument::RateLimited => Self::NotProcessed(NotProcessed::RateLimited),
            OutcomeDocument::RowBudget => Self::NotProcessed(NotProcessed::RowBudget),
            OutcomeDocument::ImageUpload => Self::NotProcessed(NotProcessed::ImageUpload),
            OutcomeDocument::ImageStorage => Self::NotProcessed(NotProcessed::ImageStorage),
            OutcomeDocument::DailyQuota => Self::NotProcessed(NotProcessed::DailyQuota),
            OutcomeDocument::DailyQuotaUntil(at, observed) => {
                Self::NotProcessed(NotProcessed::DailyQuotaUntil(
                    tallyline_submission::api::model::TokenQuotaReset::new(
                        Timestamp::from_seconds(at),
                        observed.map(Timestamp::from_seconds),
                    ),
                ))
            }
            OutcomeDocument::UpdateRequired => Self::Paused(
                tallyline_submission::api::model::SubmissionPauseReason::UpdateRequired,
            ),
            OutcomeDocument::DuplicateCooldown => {
                Self::Held(tallyline_submission::api::model::SubmissionHoldReason::Cooldown)
            }
            OutcomeDocument::PossiblyAlreadyReceived => {
                Self::Returned(SubmissionReturnReason::PossiblyAlreadyReceived)
            }
            OutcomeDocument::Unknown => Self::Unknown,
            OutcomeDocument::Rejected => Self::Rejected,
            OutcomeDocument::AppToken => {
                Self::Paused(tallyline_submission::api::model::SubmissionPauseReason::AppToken)
            }
            OutcomeDocument::AcceptanceClosed => {
                Self::Held(tallyline_submission::api::model::SubmissionHoldReason::AcceptanceClosed)
            }
            OutcomeDocument::ApiChanged => {
                Self::Held(tallyline_submission::api::model::SubmissionHoldReason::ApiChanged)
            }
            OutcomeDocument::DryRunSucceeded => Self::DryRunSucceeded,
            OutcomeDocument::Partial => Self::Partial,
            OutcomeDocument::ConnectFailure => Self::NotProcessed(NotProcessed::ConnectFailure),
            OutcomeDocument::ServiceUnavailable => {
                Self::NotProcessed(NotProcessed::ServiceUnavailable)
            }
            OutcomeDocument::ScreenshotRequired => {
                Self::Returned(SubmissionReturnReason::ScreenshotRequired)
            }
            OutcomeDocument::InvalidObservationTime => {
                Self::Returned(SubmissionReturnReason::InvalidObservationTime)
            }
        }
    }
}
