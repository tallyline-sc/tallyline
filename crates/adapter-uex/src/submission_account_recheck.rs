// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only account recheck after a submission key refusal.

use crate::api::{ReadError, SecretKey, UexReader};
use tallyline_submission::api::model::SubmissionPauseReason;

impl UexReader {
    /// Checks the original account using the secret key alone after a refused write.
    pub async fn recheck_submission_account(
        &self,
        key: &SecretKey,
        expected_account: &str,
    ) -> SubmissionPauseReason {
        match self.account(key).await {
            Ok(account)
                if account.username == expected_account
                    && account.is_datarunner
                    && !account.is_datarunner_banned =>
            {
                SubmissionPauseReason::KeyChecked
            }
            Ok(_) => SubmissionPauseReason::Reauthenticate,
            Err(ReadError::Rejected {
                http_status, code, ..
            }) if matches!(http_status, 401 | 403)
                || crate::submission_code::key_refusal(&code) =>
            {
                SubmissionPauseReason::Reauthenticate
            }
            Err(_) => SubmissionPauseReason::KeyCheckUnavailable,
        }
    }
}
