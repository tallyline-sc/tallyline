// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Storage handles prepared before application workers start normal processing.

use std::collections::BTreeMap;
use tallyline_adapter_files::api::ConfigFile;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_ui::api::model::ImportIssue;

/// Settings and cache after coordinated bootstrap migrations.
pub struct PreparedStorage {
    /// At least one directory is accessible to other users.
    pub permissions_warning: bool,
    /// The single settings writer, containing only the current schema.
    pub settings: ConfigFile,
    /// The SQLite connection to move to the owning reference worker.
    pub cache: SqliteReferenceCache,
    /// File counts by refusal reason immediately after recovering interrupted decodes.
    pub startup_issues: BTreeMap<ImportIssue, u64>,
}

pub use crate::build_info::{BuildInformation, BuildInformationError, BuildKind, BuildTarget};

pub use crate::receipt_lookup::{HttpAdmissionFailure, ReceiptLookupOutcome};

pub use crate::capture_intake::FolderScan;
