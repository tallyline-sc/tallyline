// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Aggregate local working-copy sizes without paths, identities or pixels.

/// Regular files and their combined logical lengths in one retention category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelFootprint {
    /// Distinct directory entries.
    pub files: u64,
    /// Sum of reported lengths, independent of compression and filesystem blocks.
    pub bytes: u64,
}

/// Metadata snapshot from a local check, without authority to remove files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelUsage {
    /// Published pairs referenced by open OCR Drafts.
    pub open: PanelFootprint,
    /// Published pairs without a current Draft.
    pub unassigned: PanelFootprint,
    /// Temporary files awaiting publication.
    pub pending: PanelFootprint,
    /// Expected pairs with no directory entry.
    pub missing: usize,
    /// Recognised entries that could not be measured safely.
    pub unavailable: u64,
}
