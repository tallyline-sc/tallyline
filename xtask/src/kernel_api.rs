// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reviewed top-level names of the shared kernel, including explicit re-exports.

use std::collections::BTreeSet;

const API: &[&str] = &["Clock", "sample_area", "sample_bilinear"];
const MODEL: &[&str] = &[
    "AgeConfirmation",
    "AgeValidity",
    "AreaSampleError",
    "CaptureId",
    "CivilTime",
    "CommodityId",
    "ContainerSize",
    "Delta",
    "EventId",
    "EventSource",
    "FactionAffinity",
    "FolderLocation",
    "ImageRaster",
    "InvalidDecimal",
    "InvalidFactionAffinity",
    "InvalidGeometry",
    "InvalidObservationAge",
    "InvalidRaster",
    "MAX_SUBMISSION_ROWS",
    "ObservationAgeSettings",
    "Percent",
    "PrecisionUnavailable",
    "PricePerScu",
    "ProjectiveMap",
    "ReleaseVersion",
    "ReportId",
    "ReportType",
    "RowId",
    "ScuQuantity",
    "SubmissionJobId",
    "SubmissionMode",
    "TerminalId",
    "Timestamp",
    "TradeSide",
    "UexEnvironment",
    "UexReportId",
];

pub(crate) fn check(api: &[String], model: &[String]) -> Result<(), String> {
    let mut changes = Vec::new();
    compare("api", API, api, &mut changes);
    compare("api::model", MODEL, model, &mut changes);
    if changes.is_empty() {
        Ok(())
    } else {
        Err(changes.join(", "))
    }
}

fn compare(module: &str, expected: &[&str], names: &[String], changes: &mut Vec<String>) {
    let mut remaining: BTreeSet<_> = expected.iter().copied().collect();
    for name in names {
        if !remaining.remove(name.as_str()) {
            changes.push(format!("unexpected export {module}::{name}"));
        }
    }
    for name in remaining {
        changes.push(format!("missing export {module}::{name}"));
    }
}
