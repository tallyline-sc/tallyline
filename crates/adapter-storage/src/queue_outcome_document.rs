// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable submission results and their account checks without credentials.

use crate::error_code_document::ErrorCodeDocument;
use crate::queue_client_version::ClientVersionDocument;
use serde::{Deserialize, Serialize};
use tallyline_shared_kernel::api::model::{Timestamp, UexReportId};
use tallyline_submission::api::model::{
    JobId, NotProcessed, RowFailureSource, SubmissionAccountCheck, SubmissionCorrection,
    SubmissionPauseReason, SubmissionRejection, SubmissionRepositoryError, SubmissionRequest,
    SubmissionResult, SubmissionReturnReason, VerifiedUexReport,
};

fn invalid<T>(_: T) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Invalid
}
fn timestamp(value: &str) -> Result<Timestamp, SubmissionRepositoryError> {
    crate::reference_cache::timestamp(value).map_err(invalid)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResultDocument {
    AccountRefusal(
        Option<ErrorCodeDocument>,
        u16,
        AccountCheckDocument,
        Box<ResultDocument>,
        Box<ResultDocument>,
    ),
    PausedCode(ErrorCodeDocument, Box<ResultDocument>),
    DuplicateEvidence(u64),
    RateLimitedCode(ErrorCodeDocument),
    Rechecked(ErrorCodeDocument, Box<ResultDocument>),
    PartialError(ErrorCodeDocument, Option<usize>),
    PartialEvidence(
        ErrorCodeDocument,
        Option<usize>,
        FailureSourceDocument,
        Vec<ReceiptDocument>,
    ),
    NeedsOutcomeCheck(ErrorCodeDocument, u16),
    Rejected(ErrorCodeDocument),
    PermanentRefusal(ErrorCodeDocument, CorrectionDocument),
    ProductionAccepted(Vec<IdDocument>),
    ProductionSucceeded(Vec<ReceiptDocument>),
    DryRunSucceeded,
    Partial(Vec<IdDocument>),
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

    Unknown,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdDocument {
    pub(crate) id: u64,
    pub(crate) date_added: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReceiptDocument {
    pub(crate) id: u64,
    pub(crate) row: u64,
    pub(crate) date_added: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AccountCheckDocument {
    NotRequired,
    Pending,
    Completed(Box<ResultDocument>),
}
impl From<SubmissionAccountCheck> for AccountCheckDocument {
    fn from(value: SubmissionAccountCheck) -> Self {
        match value {
            SubmissionAccountCheck::NotRequired => Self::NotRequired,
            SubmissionAccountCheck::Pending => Self::Pending,
            SubmissionAccountCheck::Completed(reason) => Self::Completed(Box::new(
                ResultDocument::from(&SubmissionResult::Paused(reason)),
            )),
        }
    }
}
impl AccountCheckDocument {
    pub(crate) fn restore(
        self,
        request: &SubmissionRequest,
        sent: Option<Timestamp>,
    ) -> Result<SubmissionAccountCheck, SubmissionRepositoryError> {
        Ok(match self {
            Self::NotRequired => SubmissionAccountCheck::NotRequired,
            Self::Pending => SubmissionAccountCheck::Pending,
            Self::Completed(reason) => {
                SubmissionAccountCheck::Completed(reason.restore_pause(request, sent)?)
            }
        })
    }
}

fn id_document(value: &UexReportId) -> IdDocument {
    IdDocument {
        id: value.id(),
        date_added: value.date_added().millis().to_string(),
    }
}
fn restore_id(value: IdDocument) -> Result<UexReportId, SubmissionRepositoryError> {
    UexReportId::new(value.id, timestamp(&value.date_added)?)
        .ok_or(SubmissionRepositoryError::Invalid)
}
impl From<&SubmissionResult> for ResultDocument {
    fn from(value: &SubmissionResult) -> Self {
        match value {
            SubmissionResult::ProductionAccepted(ids) => {
                Self::ProductionAccepted(ids.iter().map(id_document).collect())
            }
            SubmissionResult::ProductionSucceeded(receipts) => {
                Self::ProductionSucceeded(receipts.iter().map(ReceiptDocument::from).collect())
            }
            SubmissionResult::DryRunSucceeded => Self::DryRunSucceeded,
            SubmissionResult::Partial(ids) => Self::Partial(ids.iter().map(id_document).collect()),
            SubmissionResult::NotProcessed(NotProcessed::ConnectFailure) => Self::ConnectFailure,
            SubmissionResult::NotProcessed(NotProcessed::ServiceUnavailable) => {
                Self::ServiceUnavailable
            }
            SubmissionResult::Returned(SubmissionReturnReason::ScreenshotRequired) => {
                Self::ScreenshotRequired
            }
            SubmissionResult::Returned(SubmissionReturnReason::InvalidObservationTime) => {
                Self::InvalidObservationTime
            }
            SubmissionResult::Returned(SubmissionReturnReason::PreflightChanged) => {
                Self::PreflightChanged
            }
            SubmissionResult::Returned(SubmissionReturnReason::MaxRowsExceeded) => {
                Self::MaxRowsExceeded
            }
            SubmissionResult::Returned(SubmissionReturnReason::TerminalNotFound) => {
                Self::TerminalNotFound
            }
            SubmissionResult::Returned(SubmissionReturnReason::InvalidScreenshot) => {
                Self::InvalidScreenshot
            }
            SubmissionResult::Returned(SubmissionReturnReason::ScreenshotTooLarge) => {
                Self::ScreenshotTooLarge
            }
            SubmissionResult::AccountRefusal {
                code,
                http_status,
                reason,
                check,
                outcome,
            } => Self::AccountRefusal(
                code.as_ref().map(ErrorCodeDocument::from),
                *http_status,
                (*check).into(),
                Box::new(Self::from(&SubmissionResult::Paused(*reason))),
                Box::new(Self::from(outcome.as_ref())),
            ),
            SubmissionResult::PartialError {
                code,
                row,
                source,
                receipts,
            } => Self::PartialEvidence(
                ErrorCodeDocument::from(code),
                *row,
                (*source).into(),
                receipts.iter().map(ReceiptDocument::from).collect(),
            ),
            SubmissionResult::NeedsOutcomeCheck { code, http_status } => {
                Self::NeedsOutcomeCheck(ErrorCodeDocument::from(code), *http_status)
            }
            SubmissionResult::Rechecked { code, outcome } => Self::Rechecked(
                ErrorCodeDocument::from(code),
                Box::new(Self::from(outcome.as_ref())),
            ),
            SubmissionResult::RateLimitedCode(code) => {
                Self::RateLimitedCode(ErrorCodeDocument::from(code))
            }
            SubmissionResult::NotProcessed(NotProcessed::RateLimited) => Self::RateLimited,
            SubmissionResult::NotProcessed(NotProcessed::RowBudget) => Self::RowBudget,
            SubmissionResult::NotProcessed(NotProcessed::ImageUpload) => Self::ImageUpload,
            SubmissionResult::NotProcessed(NotProcessed::ImageStorage) => Self::ImageStorage,
            SubmissionResult::NotProcessed(NotProcessed::DailyQuota) => Self::DailyQuota,
            SubmissionResult::NotProcessed(NotProcessed::DailyQuotaUntil(at)) => {
                Self::DailyQuotaUntil(
                    at.reset().seconds(),
                    at.observed_at().map(|at| at.seconds()),
                )
            }
            SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::Cooldown,
            ) => Self::DuplicateCooldown,
            SubmissionResult::DuplicateEvidence(job) => Self::DuplicateEvidence(job.0),
            SubmissionResult::Returned(SubmissionReturnReason::PossiblyAlreadyReceived) => {
                Self::PossiblyAlreadyReceived
            }
            SubmissionResult::PausedCode { code, reason } => Self::PausedCode(
                ErrorCodeDocument::from(code),
                Box::new(Self::from(&SubmissionResult::Paused(*reason))),
            ),
            SubmissionResult::Unknown => Self::Unknown,
            SubmissionResult::Rejected(refusal) => Self::PermanentRefusal(
                ErrorCodeDocument::from(refusal.code()),
                refusal.correction().into(),
            ),
            SubmissionResult::VersionLockedOut(version) => {
                Self::VersionLockedOut(version.map(ClientVersionDocument))
            }
            SubmissionResult::Paused(reason) => match reason {
                SubmissionPauseReason::AppToken => Self::AppToken,
                SubmissionPauseReason::UpdateRequired => Self::UpdateRequired,
                SubmissionPauseReason::KeyChecked => Self::KeyChecked,
                SubmissionPauseReason::Reauthenticate => Self::Reauthenticate,
                SubmissionPauseReason::KeyCheckUnavailable => Self::KeyCheckUnavailable,
            },
            SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::AcceptanceClosed,
            ) => Self::AcceptanceClosed,
            SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::ApiChanged,
            ) => Self::ApiChanged,
        }
    }
}
impl ResultDocument {
    pub(crate) fn restore_pause(
        self,
        request: &SubmissionRequest,
        sent_at: Option<Timestamp>,
    ) -> Result<SubmissionPauseReason, SubmissionRepositoryError> {
        let SubmissionResult::Paused(reason) = self.restore(request, sent_at)? else {
            return Err(SubmissionRepositoryError::Invalid);
        };
        Ok(reason)
    }

    pub(crate) fn restore(
        self,
        request: &SubmissionRequest,
        sent_at: Option<Timestamp>,
    ) -> Result<SubmissionResult, SubmissionRepositoryError> {
        Ok(match self {
            Self::ProductionAccepted(ids) => SubmissionResult::ProductionAccepted(
                ids.into_iter().map(restore_id).collect::<Result<_, _>>()?,
            ),
            Self::ProductionSucceeded(receipts) => SubmissionResult::ProductionSucceeded(
                receipts
                    .into_iter()
                    .map(|receipt| receipt.restore(request, sent_at))
                    .collect::<Result<_, _>>()?,
            ),
            Self::DryRunSucceeded => SubmissionResult::DryRunSucceeded,
            Self::Partial(ids) => SubmissionResult::Partial(
                ids.into_iter().map(restore_id).collect::<Result<_, _>>()?,
            ),
            Self::ConnectFailure => SubmissionResult::NotProcessed(NotProcessed::ConnectFailure),
            Self::ServiceUnavailable => {
                SubmissionResult::NotProcessed(NotProcessed::ServiceUnavailable)
            }
            Self::ScreenshotRequired => {
                SubmissionResult::Returned(SubmissionReturnReason::ScreenshotRequired)
            }
            Self::InvalidObservationTime => {
                SubmissionResult::Returned(SubmissionReturnReason::InvalidObservationTime)
            }
            Self::PreflightChanged => {
                SubmissionResult::Returned(SubmissionReturnReason::PreflightChanged)
            }
            Self::VersionLockedOut(version) => {
                SubmissionResult::VersionLockedOut(version.map(|version| version.0))
            }
            Self::KeyChecked => SubmissionResult::Paused(SubmissionPauseReason::KeyChecked),
            Self::Reauthenticate => SubmissionResult::Paused(SubmissionPauseReason::Reauthenticate),
            Self::KeyCheckUnavailable => {
                SubmissionResult::Paused(SubmissionPauseReason::KeyCheckUnavailable)
            }
            Self::MaxRowsExceeded => {
                SubmissionResult::Returned(SubmissionReturnReason::MaxRowsExceeded)
            }
            Self::TerminalNotFound => {
                SubmissionResult::Returned(SubmissionReturnReason::TerminalNotFound)
            }
            Self::InvalidScreenshot => {
                SubmissionResult::Returned(SubmissionReturnReason::InvalidScreenshot)
            }
            Self::ScreenshotTooLarge => {
                SubmissionResult::Returned(SubmissionReturnReason::ScreenshotTooLarge)
            }
            Self::AccountRefusal(code, http_status, check, reason, outcome) => {
                let reason = reason.restore_pause(request, sent_at)?;
                SubmissionResult::AccountRefusal {
                    code: match code {
                        Some(code) => Some(code.restore()?),
                        None => None,
                    },
                    http_status,
                    check: check.restore(request, sent_at)?,
                    reason,
                    outcome: Box::new(outcome.restore(request, sent_at)?),
                }
            }
            Self::PartialError(code, row) => SubmissionResult::PartialError {
                code: code.restore()?,
                row,
                source: if row.is_some() {
                    RowFailureSource::Unspecified
                } else {
                    RowFailureSource::Unmapped
                },
                receipts: Vec::new(),
            },
            Self::PartialEvidence(code, row, source, receipts) => SubmissionResult::PartialError {
                code: code.restore()?,
                row,
                source: source.into(),
                receipts: receipts
                    .into_iter()
                    .map(|receipt| receipt.restore(request, sent_at))
                    .collect::<Result<_, _>>()?,
            },
            Self::NeedsOutcomeCheck(code, http_status) => SubmissionResult::NeedsOutcomeCheck {
                code: code.restore()?,
                http_status,
            },
            Self::Rechecked(code, outcome) => SubmissionResult::Rechecked {
                code: code.restore()?,
                outcome: Box::new(outcome.restore(request, sent_at)?),
            },
            Self::RateLimitedCode(code) => SubmissionResult::RateLimitedCode(code.restore()?),
            Self::RateLimited => SubmissionResult::NotProcessed(NotProcessed::RateLimited),
            Self::RowBudget => SubmissionResult::NotProcessed(NotProcessed::RowBudget),
            Self::ImageUpload => SubmissionResult::NotProcessed(NotProcessed::ImageUpload),
            Self::ImageStorage => SubmissionResult::NotProcessed(NotProcessed::ImageStorage),
            Self::DailyQuota => SubmissionResult::NotProcessed(NotProcessed::DailyQuota),
            Self::DailyQuotaUntil(at, observed) => {
                SubmissionResult::NotProcessed(NotProcessed::DailyQuotaUntil(
                    tallyline_submission::api::model::TokenQuotaReset::new(
                        Timestamp::from_seconds(at),
                        observed.map(Timestamp::from_seconds),
                    ),
                ))
            }
            Self::UpdateRequired => SubmissionResult::Paused(SubmissionPauseReason::UpdateRequired),
            Self::DuplicateCooldown => SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::Cooldown,
            ),
            Self::DuplicateEvidence(id) => SubmissionResult::DuplicateEvidence(JobId(id)),
            Self::PossiblyAlreadyReceived => {
                SubmissionResult::Returned(SubmissionReturnReason::PossiblyAlreadyReceived)
            }
            Self::PausedCode(code, outcome) => {
                let reason = outcome.restore_pause(request, sent_at)?;
                SubmissionResult::PausedCode {
                    code: code.restore()?,
                    reason,
                }
            }
            Self::Unknown => SubmissionResult::Unknown,
            Self::Rejected(code) => {
                let code = code.restore()?;
                let correction = if code.as_str() == "invalid_game_version" {
                    SubmissionCorrection::NewCapture
                } else {
                    SubmissionCorrection::ReviewClient
                };
                SubmissionResult::Rejected(SubmissionRejection::new(code, correction))
            }
            Self::PermanentRefusal(code, correction) => SubmissionResult::Rejected(
                SubmissionRejection::new(code.restore()?, correction.into()),
            ),
            Self::AppToken => SubmissionResult::Paused(SubmissionPauseReason::AppToken),
            Self::AcceptanceClosed => SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::AcceptanceClosed,
            ),
            Self::ApiChanged => SubmissionResult::Held(
                tallyline_submission::api::model::SubmissionHoldReason::ApiChanged,
            ),
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CorrectionDocument {
    ReviewClient,
    NewCapture,
}
impl From<SubmissionCorrection> for CorrectionDocument {
    fn from(value: SubmissionCorrection) -> Self {
        match value {
            SubmissionCorrection::ReviewClient => Self::ReviewClient,
            SubmissionCorrection::NewCapture => Self::NewCapture,
        }
    }
}
impl From<CorrectionDocument> for SubmissionCorrection {
    fn from(value: CorrectionDocument) -> Self {
        match value {
            CorrectionDocument::ReviewClient => Self::ReviewClient,
            CorrectionDocument::NewCapture => Self::NewCapture,
        }
    }
}

impl From<&VerifiedUexReport> for ReceiptDocument {
    fn from(proof: &VerifiedUexReport) -> Self {
        Self {
            id: proof.id(),
            row: proof.row().0,
            date_added: proof.date_added().millis().to_string(),
        }
    }
}
impl ReceiptDocument {
    fn restore(
        self,
        request: &SubmissionRequest,
        sent_at: Option<Timestamp>,
    ) -> Result<VerifiedUexReport, SubmissionRepositoryError> {
        let row = request
            .rows()
            .iter()
            .find(|row| row.id().0 == self.row)
            .ok_or(SubmissionRepositoryError::Invalid)?;
        VerifiedUexReport::from_lookup_at(
            self.id,
            request.header().terminal,
            row.commodity(),
            timestamp(&self.date_added)?,
            request,
            sent_at.ok_or(SubmissionRepositoryError::Invalid)?,
        )
        .map_err(invalid)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FailureSourceDocument {
    Unmapped,
    Index,
    Commodity,
    Unspecified,
}
impl From<RowFailureSource> for FailureSourceDocument {
    fn from(source: RowFailureSource) -> Self {
        match source {
            RowFailureSource::Unmapped => Self::Unmapped,
            RowFailureSource::Index => Self::Index,
            RowFailureSource::Commodity => Self::Commodity,
            RowFailureSource::Unspecified => Self::Unspecified,
        }
    }
}
impl From<FailureSourceDocument> for RowFailureSource {
    fn from(source: FailureSourceDocument) -> Self {
        match source {
            FailureSourceDocument::Unmapped => Self::Unmapped,
            FailureSourceDocument::Index => Self::Index,
            FailureSourceDocument::Commodity => Self::Commodity,
            FailureSourceDocument::Unspecified => Self::Unspecified,
        }
    }
}
