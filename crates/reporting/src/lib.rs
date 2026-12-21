// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reporting owns Draft commands, scan grouping and persistence contracts.

#![forbid(unsafe_code)]

pub mod api;
mod application;
mod assessment;
mod attachment;
mod cargo_deviation;
mod cargo_review;
mod confirmation;
mod deviation_assessor;
mod price_assessment;
mod report;
mod report_group;
mod report_grouper;
mod scan_for_grouping;

mod manual_review;
mod missing_review;
mod price_confirmation;
mod stock_assessment;

mod stock_confirmation;

mod stock_settings;

mod numeric_readiness;

mod manual_reviewer;

mod submission_gate;

mod observation_history;
