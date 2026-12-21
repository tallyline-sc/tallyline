// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! SQLite persistence, consistent backups, forward migrations and reference repositories.

#![forbid(unsafe_code)]

pub mod api;
mod backup;
mod migration;
mod ocr_cards;
mod ocr_choices;
mod ocr_corners;
mod ocr_create;
mod ocr_findings;
mod ocr_header;
mod ocr_numbers;
mod ocr_page;
mod ocr_panel_owners;
mod ocr_read;
mod parameter_document;
mod prior_document;
mod processed_files;
mod reference_cache;
mod reports;
mod rollback;
mod rollback_files;
mod rollback_journal;
mod snapshot_path;
mod status_document;
mod terminal_document;
mod version_observations;

mod screenshot_policy;

mod report_fixable_reason;
mod report_lifecycle;

mod error_code_document;
mod legacy_row_failure;
mod queue_client_version;
mod queue_document;
mod queue_outcome_document;
mod submission_service_fences;

mod queue;

mod accepted_priors;

mod receipt_enrichment;

mod manual_dispatch;

mod event_outbox;

mod reference_consistency;

mod queue_account_evidence;
mod queue_attempt_outcome;

mod resolution_action_document;

mod cooldown_split;
mod draft_copy;
mod resolution_draft;

mod report_history;

mod token_quota;

mod authenticated_quota;

mod lifecycle_document;
mod submission_lifecycle;

mod lifecycle_record;
mod lifecycle_source;

mod lifecycle_binding;
mod submission_request_document;

mod withdrawal_document;

mod withdrawal_record;

mod submission_withdrawal;
