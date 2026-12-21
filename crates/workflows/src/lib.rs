// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cross-context application settings and lifecycle workflows.

#![forbid(unsafe_code)]

pub mod api;

mod attachments;
mod capture_queue;
mod cargo_review;
mod diagnostics;
mod draft_evidence;
mod group_review;
mod observed_commodity;
mod ocr_decision;
mod ocr_draft;
mod ocr_merge_plan;
mod ocr_merge_preview;
mod ocr_page_order;
mod ocr_price;
mod ocr_reading;
mod ocr_split;
mod ocr_version_choice;
mod panel_copies;
mod panel_reserve;
mod panel_usage;
mod selected_shop;
mod shop_comparison;
mod shop_worksheet;
mod submission_priors;
mod version_stamp_max_age;

mod submission_request;

mod manual_release;
mod observe_game_versions;
mod scan_versions;

mod submission_delivery;

mod submission_queue;

mod submission_history;

mod receipt_enrichment;

mod manual_dispatch;

mod event_outbox;

mod cooldown_split;
mod resolution_draft;

mod submission_lifecycle;

mod submission_withdrawal;

mod tone_notices;
