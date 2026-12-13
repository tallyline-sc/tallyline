// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed HTTP and API response summaries for the public connection test.

use super::{Catalogue, Message};
use fluent_bundle::FluentArgs;
use tallyline_reference_data::api::model::{ApiStatus, ConnectionBody};
use tallyline_shared_kernel::api::model::Timestamp;

impl Catalogue {
    pub(crate) fn connection_response(
        &self,
        http_status: u16,
        body: &ConnectionBody,
        observed_at: Timestamp,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("http", http_status.to_string());
        let message = match body {
            ConnectionBody::StatusLevels { buy, sell } => {
                args.set("status", self.api_status(ApiStatus::Ok));
                args.set("buy", *buy);
                args.set("sell", *sell);
                Message::MenuConnectionLevels
            }
            ConnectionBody::Rejected(status) => {
                args.set("status", self.api_status(*status));
                Message::MenuConnectionRejected
            }
            ConnectionBody::Invalid(status) => {
                args.set("status", self.api_status(*status));
                Message::MenuConnectionInvalid
            }
            ConnectionBody::NonJson { cf_ray } => {
                let ray = cf_ray
                    .as_deref()
                    .unwrap_or_else(|| self.label(Message::ReferenceRayUnavailable));
                args.set("ray", ray);
                args.set(
                    "time",
                    crate::attachment_views::format_time(observed_at, self),
                );
                Message::MenuConnectionNonJson
            }
            ConnectionBody::TooLarge => Message::MenuConnectionTooLarge,
            ConnectionBody::Interrupted => Message::MenuConnectionInterrupted,
            ConnectionBody::Redirect => Message::MenuConnectionRedirect,
        };
        self.format(message, &args)
    }

    fn api_status(&self, status: ApiStatus) -> &str {
        match status {
            ApiStatus::Ok => "ok",
            ApiStatus::Error => "error",
            ApiStatus::ServiceUnavailable => "service_unavailable",
            ApiStatus::ExceededDailyQuota => "exceeded_daily_quota",
            ApiStatus::Masked => self.label(Message::MenuConnectionMasked),
            ApiStatus::Missing => self.label(Message::MenuConnectionMissing),
        }
    }
}
