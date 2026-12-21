// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Register-only lookup and exact selection checks for a queue retry.

use super::refusal_issue;
use tallyline_adapter_files::api as files;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::{ProcessedFile, Refusal};
use tallyline_ui::api::model::{RetryFile, RetryLookup, RetryResult};

fn review(file: &ProcessedFile, reason: Refusal) -> RetryFile {
    let source = file.observation();
    RetryFile {
        id: source.id,
        path: source.path.to_owned(),
        size: source.size,
        modified: source.modified,
        observed: source.observed,
        issue: refusal_issue(reason),
    }
}

/// Finds one unclaimed file and the matching enabled folders without reading image bytes.
#[must_use]
pub fn review_refusal(cache: &SqliteReferenceCache, lookup: &RetryLookup) -> RetryResult {
    if lookup.ticket.cancelled() {
        return RetryResult::Unavailable;
    }
    let (entry, reason) = match cache.next_refusal(lookup.after) {
        Ok(Some(pair)) => pair,
        Ok(None) => return RetryResult::End,
        Err(_) => return RetryResult::Unavailable,
    };
    let file = review(&entry, reason);
    let folders = lookup
        .folders
        .folders()
        .iter()
        .enumerate()
        .filter_map(|(index, folder)| files::recorded_name(folder, &file.path).map(|_| index))
        .collect();
    RetryResult::Found { file, folders }
}

#[cfg(windows)]
pub(super) fn selected(
    cache: &SqliteReferenceCache,
    shown: &RetryFile,
) -> std::io::Result<ProcessedFile> {
    use std::io;
    use tallyline_adapter_storage::api::model::FileObservation;

    let stale = || io::Error::other("retry selection changed");
    let (selected, reason) = cache
        .retry_candidate(shown.id)
        .map_err(|_| io::Error::other("retry lookup failed"))?
        .ok_or_else(stale)?;
    let expected = FileObservation {
        id: shown.id,
        path: &shown.path,
        size: shown.size,
        modified: shown.modified,
        observed: shown.observed,
    };
    let current = selected.observation();
    if current != expected
        || current.path.as_os_str() != shown.path.as_os_str()
        || refusal_issue(reason) != shown.issue
    {
        return Err(stale());
    }
    Ok(selected)
}
