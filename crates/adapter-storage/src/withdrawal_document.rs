// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validated withdrawal documents retain exact source, operation and remote identities.

use crate::queue_client_version::ClientVersionDocument;
use serde::{Deserialize, Serialize};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};
use tallyline_submission::api::model::{
    StoredWithdrawalIntent, StoredWithdrawalOperation, SubmissionLifecycle,
    SubmissionRepositoryError, SubmissionWithdrawal, WithdrawalAccountCheck,
    WithdrawalAcknowledgement, WithdrawalFailure, WithdrawalOutcome,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: u8,
    source_hash: [u8; 32],
    operations: Vec<Operation>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Operation {
    operation: u64,
    row: u64,
    id: u64,
    date_added: String,
    admitted_at: String,
    checked_at: String,
    outcome: Option<Outcome>,
    completed_at: Option<String>,
    account_checks: Vec<AccountCheck>,
    acknowledgement: Option<Acknowledgement>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AccountCheck {
    Verified(String),
    Rejected(String),
    Unavailable(String),
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Acknowledgement {
    Confirmed,
    Updated(ClientVersionDocument),
    Revalidated(String),
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Removed(String),
    Failed(Failure),
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Failure {
    Unavailable,
    AppToken,
    CheckAccount,
    UpdateRequired(Option<ClientVersionDocument>),
    AcceptanceClosed,
    DailyQuota,
    RateLimited,
    ApiChanged,
    InvalidResponse,
    NotFound,
    Consolidated,
    Uncertain,
    Interrupted,
}
fn invalid<T>(_: T) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Invalid
}
fn time(value: &str) -> Result<Timestamp, SubmissionRepositoryError> {
    let at = crate::reference_cache::timestamp(value).map_err(invalid)?;
    if at.millis().to_string() != value {
        return Err(SubmissionRepositoryError::Invalid);
    }
    Ok(at)
}
impl From<WithdrawalFailure> for Failure {
    fn from(value: WithdrawalFailure) -> Self {
        match value {
            WithdrawalFailure::Unavailable => Self::Unavailable,
            WithdrawalFailure::AppToken => Self::AppToken,
            WithdrawalFailure::CheckAccount => Self::CheckAccount,
            WithdrawalFailure::UpdateRequired(version) => {
                Self::UpdateRequired(version.map(ClientVersionDocument))
            }
            WithdrawalFailure::AcceptanceClosed => Self::AcceptanceClosed,
            WithdrawalFailure::DailyQuota => Self::DailyQuota,
            WithdrawalFailure::RateLimited => Self::RateLimited,
            WithdrawalFailure::ApiChanged => Self::ApiChanged,
            WithdrawalFailure::InvalidResponse => Self::InvalidResponse,
            WithdrawalFailure::NotFound => Self::NotFound,
            WithdrawalFailure::Consolidated => Self::Consolidated,
            WithdrawalFailure::Uncertain => Self::Uncertain,
            WithdrawalFailure::Interrupted => Self::Interrupted,
        }
    }
}
impl From<Failure> for WithdrawalFailure {
    fn from(value: Failure) -> Self {
        match value {
            Failure::Unavailable => Self::Unavailable,
            Failure::AppToken => Self::AppToken,
            Failure::CheckAccount => Self::CheckAccount,
            Failure::UpdateRequired(version) => Self::UpdateRequired(version.map(|value| value.0)),
            Failure::AcceptanceClosed => Self::AcceptanceClosed,
            Failure::DailyQuota => Self::DailyQuota,
            Failure::RateLimited => Self::RateLimited,
            Failure::ApiChanged => Self::ApiChanged,
            Failure::InvalidResponse => Self::InvalidResponse,
            Failure::NotFound => Self::NotFound,
            Failure::Consolidated => Self::Consolidated,
            Failure::Uncertain => Self::Uncertain,
            Failure::Interrupted => Self::Interrupted,
        }
    }
}
pub(crate) fn encode(
    source: &SubmissionLifecycle,
    ledger: &SubmissionWithdrawal,
) -> Result<String, SubmissionRepositoryError> {
    let operations = ledger
        .operations()
        .iter()
        .map(|operation| {
            let claim = operation.claim();
            Operation {
                operation: claim.operation().get(),
                row: claim.row().0,
                id: claim.receipt().id(),
                date_added: claim.receipt().date_added().millis().to_string(),
                admitted_at: claim.admitted_at().millis().to_string(),
                checked_at: claim.checked_at().millis().to_string(),
                completed_at: operation.completed_at().map(|at| at.millis().to_string()),
                account_checks: operation
                    .account_checks()
                    .iter()
                    .map(|value| match value {
                        WithdrawalAccountCheck::Unavailable(at) => {
                            AccountCheck::Unavailable(at.millis().to_string())
                        }
                        WithdrawalAccountCheck::Verified(at) => {
                            AccountCheck::Verified(at.millis().to_string())
                        }
                        WithdrawalAccountCheck::Rejected(at) => {
                            AccountCheck::Rejected(at.millis().to_string())
                        }
                    })
                    .collect(),
                acknowledgement: operation.acknowledgement().map(|value| match value {
                    WithdrawalAcknowledgement::Revalidated(at) => {
                        Acknowledgement::Revalidated(at.millis().to_string())
                    }
                    WithdrawalAcknowledgement::Confirmed => Acknowledgement::Confirmed,
                    WithdrawalAcknowledgement::Updated(version) => {
                        Acknowledgement::Updated(ClientVersionDocument(version))
                    }
                }),
                outcome: operation.outcome().map(|outcome| match outcome {
                    WithdrawalOutcome::Succeeded(at) => Outcome::Removed(at.millis().to_string()),
                    WithdrawalOutcome::Failed(failure) => Outcome::Failed((*failure).into()),
                }),
            }
        })
        .collect();
    serde_json::to_string(&Document {
        format: 1,
        source_hash: crate::lifecycle_binding::hash(source.source())?,
        operations,
    })
    .map_err(invalid)
}
pub(crate) fn decode(
    source: &SubmissionLifecycle,
    revision: u64,
    encoded: &str,
) -> Result<SubmissionWithdrawal, SubmissionRepositoryError> {
    let document: Document = serde_json::from_str(encoded).map_err(invalid)?;
    if document.format != 1
        || document.source_hash != crate::lifecycle_binding::hash(source.source())?
        || document.operations.is_empty()
    {
        return Err(SubmissionRepositoryError::Invalid);
    }
    let operations = document
        .operations
        .into_iter()
        .map(|operation| {
            let receipt = source
                .receipts()
                .iter()
                .find(|receipt| {
                    receipt.row().0 == operation.row
                        && receipt.id() == operation.id
                        && receipt.date_added().millis().to_string() == operation.date_added
                })
                .ok_or(SubmissionRepositoryError::Invalid)?;
            let outcome = operation
                .outcome
                .map(|outcome| {
                    Ok(match outcome {
                        Outcome::Removed(value) => {
                            let at = time(&value)?;
                            if at < receipt.date_added() {
                                return Err(SubmissionRepositoryError::Invalid);
                            }
                            WithdrawalOutcome::Succeeded(at)
                        }
                        Outcome::Failed(failure) => WithdrawalOutcome::Failed(failure.into()),
                    })
                })
                .transpose()?;
            Ok(StoredWithdrawalOperation {
                intent: StoredWithdrawalIntent {
                    operation: operation.operation,
                    row: RowId(operation.row),
                    admitted_at: time(&operation.admitted_at)?,
                    checked_at: time(&operation.checked_at)?,
                },
                outcome,
                account_checks: operation
                    .account_checks
                    .into_iter()
                    .map(|value| match value {
                        AccountCheck::Unavailable(at) => {
                            time(&at).map(WithdrawalAccountCheck::Unavailable)
                        }
                        AccountCheck::Verified(at) => {
                            time(&at).map(WithdrawalAccountCheck::Verified)
                        }
                        AccountCheck::Rejected(at) => {
                            time(&at).map(WithdrawalAccountCheck::Rejected)
                        }
                    })
                    .collect::<Result<_, _>>()?,
                acknowledgement: operation
                    .acknowledgement
                    .map(|value| match value {
                        Acknowledgement::Confirmed => Ok(WithdrawalAcknowledgement::Confirmed),
                        Acknowledgement::Updated(version) => {
                            Ok(WithdrawalAcknowledgement::Updated(version.0))
                        }
                        Acknowledgement::Revalidated(at) => {
                            time(&at).map(WithdrawalAcknowledgement::Revalidated)
                        }
                    })
                    .transpose()?,
                completed_at: operation.completed_at.as_deref().map(time).transpose()?,
            })
        })
        .collect::<Result<Vec<_>, SubmissionRepositoryError>>()?;
    SubmissionWithdrawal::reconstitute(source, revision, operations).map_err(invalid)
}
