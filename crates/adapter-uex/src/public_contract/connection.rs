// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed display projection of the public status route.

use super::{PublicContractEndpoint, envelope, status_codes};
use crate::api::UexReader;
use crate::transport::CappedResponse;
use serde_json::Value;
use tallyline_reference_data::api::model::{ApiStatus, ConnectionBody, ConnectionResult};

impl UexReader {
    /// Tests the configured origin once without credentials, retries or updates to server time.
    pub async fn test_connection(&self) -> ConnectionResult {
        self.transport.test_connection().await
    }
}

pub(crate) fn connection_body(response: CappedResponse) -> ConnectionBody {
    let Ok(value) = serde_json::from_slice::<Value>(&response.body) else {
        return ConnectionBody::NonJson {
            cf_ray: response.cf_ray,
        };
    };
    let status = match value.get("status").and_then(Value::as_str) {
        Some("ok") => ApiStatus::Ok,
        Some("error") => ApiStatus::Error,
        Some("service_unavailable") => ApiStatus::ServiceUnavailable,
        Some("exceeded_daily_quota") => ApiStatus::ExceededDailyQuota,
        Some(_) => ApiStatus::Masked,
        None => return ConnectionBody::Invalid(ApiStatus::Missing),
    };
    if status != ApiStatus::Ok {
        return ConnectionBody::Rejected(status);
    }
    if envelope::validate(&value, response.http_status).is_err() {
        return ConnectionBody::Invalid(status);
    }
    match status_codes::extract(PublicContractEndpoint::CommoditiesStatus, &value) {
        Ok(Some(codes)) => {
            let (buy, sell) = codes.counts();
            ConnectionBody::StatusLevels { buy, sell }
        }
        Ok(None) | Err(_) => ConnectionBody::Invalid(status),
    }
}
