// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report identifiers for submissions and receipt evidence.

use serde_json::Value;
use tallyline_shared_kernel::api::model::ReportType;
use tallyline_submission::api::model::SubmissionRequest;

pub(crate) const SUBMISSION_TYPE: &str = report_type_name(SubmissionRequest::REPORT_TYPE);

pub(crate) fn matches_submission(record: &Value) -> bool {
    record
        .get("type")
        .and_then(Value::as_str)
        .and_then(parse_report_type)
        == Some(SubmissionRequest::REPORT_TYPE)
}

/// Returns the exact report identifier used by UEX.
#[must_use]
pub const fn report_type_name(kind: ReportType) -> &'static str {
    match kind {
        ReportType::Commodity => "commodity",
        ReportType::Item => "item",
        ReportType::VehicleBuy => "vehicle_buy",
        ReportType::VehicleRent => "vehicle_rent",
    }
}

/// Recognises a UEX report identifier without normalisation.
#[must_use]
pub fn parse_report_type(name: &str) -> Option<ReportType> {
    [
        ReportType::Commodity,
        ReportType::Item,
        ReportType::VehicleBuy,
        ReportType::VehicleRent,
    ]
    .into_iter()
    .find(|&kind| report_type_name(kind) == name)
}
