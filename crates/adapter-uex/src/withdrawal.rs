// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit authenticated removal of one durably claimed production row.

use crate::api::{ReadError, UexReader};
use crate::submission_code;
use crate::transport::SubmissionWriteFailure;
use serde_json::Value;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    CredentialValues, WithdrawalClaim, WithdrawalFailure, WithdrawalResponse,
};

impl UexReader {
    /// Removes one exact claimed row without mutation retries.
    ///
    /// # Errors
    /// Refuses missing admission and unusable, negative or mismatched remote evidence.
    pub async fn withdraw_row(
        &self,
        claim: WithdrawalClaim,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Result<WithdrawalResponse, WithdrawalFailure> {
        if !self.token_request_allowed(values) {
            return Err(WithdrawalFailure::Unavailable);
        }
        let token = values
            .own_token()
            .or(release_token)
            .ok_or(WithdrawalFailure::Unavailable)?;
        let bearer = format!("Bearer {token}");
        let resource = format!("data_remove/id/{}/", claim.receipt().id());
        let result = self
            .transport
            .delete(
                &resource,
                &[
                    ("Authorization", bearer.as_str()),
                    ("secret-key", values.secret_key()),
                ],
            )
            .await;
        let result = match result {
            Ok(data) => Ok(data),
            Err(SubmissionWriteFailure::Other(error)) => Err(error),
            Err(SubmissionWriteFailure::ApiChanged) => return Err(WithdrawalFailure::ApiChanged),
            Err(SubmissionWriteFailure::InconsistentStatus) => {
                return Err(WithdrawalFailure::Uncertain);
            }
            Err(SubmissionWriteFailure::Connect) => return Err(WithdrawalFailure::Unavailable),
            Err(SubmissionWriteFailure::RateLimited) => return Err(WithdrawalFailure::RateLimited),
            Err(SubmissionWriteFailure::Authentication(_)) => {
                return Err(WithdrawalFailure::CheckAccount);
            }
        };
        self.observe_read_quota(&result, values.token_scope())
            .map_err(|_| WithdrawalFailure::Uncertain)?;
        let data = result.map_err(failure)?;
        self.transport
            .process(move || Ok(parse(claim, &data)))
            .await
            .map_err(|_| WithdrawalFailure::Uncertain)?
    }
}
fn parse(claim: WithdrawalClaim, data: &Value) -> Result<WithdrawalResponse, WithdrawalFailure> {
    if data.get("type").and_then(Value::as_str) != Some("commodity") {
        return Err(WithdrawalFailure::InvalidResponse);
    }
    let id = data
        .get("id")
        .and_then(crate::submission::number)
        .ok_or(WithdrawalFailure::InvalidResponse)?;
    let at = data
        .get("date_removed")
        .and_then(crate::submission::number)
        .filter(|at| *at > 0)
        .ok_or(WithdrawalFailure::InvalidResponse)?;
    WithdrawalResponse::try_removed(claim, id, Timestamp::from_seconds(at))
        .map_err(|_| WithdrawalFailure::InvalidResponse)
}
fn failure(error: ReadError) -> WithdrawalFailure {
    match error {
        ReadError::Rejected {
            code, http_status, ..
        } => match code.as_str() {
            "report_not_found" => WithdrawalFailure::NotFound,
            "report_consolidated" => WithdrawalFailure::Consolidated,
            "exceeded_daily_quota" => WithdrawalFailure::DailyQuota,
            "requests_limit_reached" => WithdrawalFailure::RateLimited,
            "upgrade_required" => WithdrawalFailure::UpdateRequired(None),
            "invalid_token" => WithdrawalFailure::AppToken,
            code if submission_code::app_token_refusal(code) => WithdrawalFailure::AppToken,
            code if submission_code::key_refusal(code) => WithdrawalFailure::CheckAccount,
            "type_not_available" | "ptu_reports_not_allowed" => WithdrawalFailure::AcceptanceClosed,
            _ if matches!(http_status, 401 | 403) => WithdrawalFailure::CheckAccount,
            _ if http_status == 429 => WithdrawalFailure::RateLimited,
            _ => WithdrawalFailure::Uncertain,
        },
        ReadError::Malformed { .. }
        | ReadError::NotJson { .. }
        | ReadError::BodyTooLarge { .. } => WithdrawalFailure::InvalidResponse,
        ReadError::Redirect { .. } | ReadError::Transport(_) => WithdrawalFailure::Uncertain,
    }
}
