// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cancellable metadata estimates for a proposed screenshot folder.

use std::path::Path;
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{CaptureTimeSettings, ImportPreview, WatchedFolder};
use tallyline_game::api::model::GameEnvironment;

use super::{FolderScanIssue, FolderScanner};
use crate::screenshot_folder;

/// Counts that stay separate from the files admitted or skipped by time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreviewIssues {
    /// Links and Windows reparse points skipped below the selected root.
    pub links: u64,
    /// Candidates whose modification time is outside the supported range.
    pub invalid_times: u64,
    /// Entries that could not be inspected.
    pub unavailable: u64,
    /// Entries whose observed location changed during discovery.
    pub changed: u64,
}

impl PreviewIssues {
    fn record(&mut self, issue: FolderScanIssue) -> Result<(), FolderScanIssue> {
        let count = match issue {
            FolderScanIssue::RelativeRoot | FolderScanIssue::Cancelled => return Err(issue),
            FolderScanIssue::LinkSkipped => &mut self.links,
            FolderScanIssue::InvalidTime => &mut self.invalid_times,
            FolderScanIssue::ChangedLocation => &mut self.changed,
            FolderScanIssue::Unavailable(_) => &mut self.unavailable,
        };
        *count = count.saturating_add(1);
        Ok(())
    }
}

/// Path-free evidence from a complete walk before decoding and deduplication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderPreview {
    /// Channel suggested by the configured spelling before resolving root links.
    pub channel: Option<GameEnvironment>,
    /// Candidate counts under the proposed cutoff.
    pub counts: ImportPreview,
    /// Entries omitted from the time estimate.
    pub issues: PreviewIssues,
}

/// Scans metadata on the calling worker and checks cancellation between directory entries.
///
/// # Errors
/// Returns an error for an unusable or redirected root or cancellation, discarding partial counts.
pub fn preview_folder(
    folder: &WatchedFolder,
    settings: CaptureTimeSettings,
    zone: &impl LocalTimeZone,
    mut cancelled: impl FnMut() -> bool,
) -> Result<FolderPreview, FolderScanIssue> {
    if cancelled() {
        return Err(FolderScanIssue::Cancelled);
    }
    let root = Path::new(folder.location().as_os_str());
    let mut scan = FolderScanner::for_location(folder.location(), folder.selection())?;
    let mut counts = folder.cutoff().preview();
    let mut issues = PreviewIssues::default();
    while let Some(item) = scan.next_until(&mut cancelled) {
        match item.and_then(|candidate| candidate.capture_time(settings, zone)) {
            Ok(time) => counts = counts.observe(time),
            Err(issue) => issues.record(issue)?,
        }
    }
    if cancelled() {
        return Err(FolderScanIssue::Cancelled);
    }
    super::configured_root(folder.location())?;
    Ok(FolderPreview {
        channel: screenshot_folder::screenshot_folder_channel(root),
        counts,
        issues,
    })
}
