// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-source dating for a report before version confirmation.

use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{EnvironmentMapping, GameVersion, VersionAtCapture};
use tallyline_reporting::api::model::ReportGroup;
use tallyline_shared_kernel::api::model::{CaptureId, UexEnvironment};

/// Combined evidence independent of the report's release decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupVersion<'history> {
    /// Every source falls inside an observed interval for this label.
    Certain(GameVersion<'history>),
    /// Matching labels still await a subsequent observation.
    Provisional(GameVersion<'history>),
    /// At least one capture needs a user decision.
    Uncertain,
    /// The environment offers no version for at least one source.
    Unknown,
}

/// Version evidence tied to exactly one scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanVersion<'history> {
    capture: CaptureId,
    version: VersionAtCapture<'history>,
}

impl<'history> ScanVersion<'history> {
    /// Returns the capture that supplied the time.
    #[must_use]
    pub const fn capture(self) -> CaptureId {
        self.capture
    }

    /// Returns the dated version and any adjacent patch.
    #[must_use]
    pub const fn version(self) -> VersionAtCapture<'history> {
        self.version
    }
}

/// Recording-time evidence in the report's mapped UEX environment.
#[derive(Debug)]
pub struct ScanVersions<'history> {
    environment: UexEnvironment,
    sources: Vec<ScanVersion<'history>>,
}

impl<'history> ScanVersions<'history> {
    /// Returns the target used to date all scans.
    #[must_use]
    pub const fn environment(&self) -> UexEnvironment {
        self.environment
    }

    /// Retains each capture's original label and any adjacent patch.
    #[must_use]
    pub fn sources(&self) -> &[ScanVersion<'history>] {
        &self.sources
    }

    /// Assesses the weakest evidence across all sources.
    #[must_use]
    pub fn assessment(&self) -> GroupVersion<'history> {
        let mut common = None;
        let mut provisional = false;
        let mut uncertain = false;
        for source in &self.sources {
            let label = match source.version {
                VersionAtCapture::Unknown => return GroupVersion::Unknown,
                VersionAtCapture::Uncertain { .. } => {
                    uncertain = true;
                    continue;
                }
                VersionAtCapture::Provisional(label) => {
                    provisional = true;
                    label
                }
                VersionAtCapture::Certain(label) => label,
            };
            uncertain |= common
                .replace(label)
                .is_some_and(|previous| previous != label);
        }
        if uncertain {
            return GroupVersion::Uncertain;
        }
        match common {
            None => GroupVersion::Unknown,
            Some(label) if provisional => GroupVersion::Provisional(label),
            Some(label) => GroupVersion::Certain(label),
        }
    }
}

/// Dates every scan using one history snapshot, returning `None` until the first fetch.
#[must_use]
pub fn scan_versions<'history>(
    group: &ReportGroup,
    mapping: &EnvironmentMapping,
    history: &'history GameVersionHistory,
) -> Option<ScanVersions<'history>> {
    let environment = mapping.environment(group.environment());
    let sources = group
        .scans()
        .map(|scan| {
            Some(ScanVersion {
                capture: scan.capture(),
                version: history.at_capture(environment, scan.instant())?,
            })
        })
        .collect::<Option<_>>()?;
    Some(ScanVersions {
        environment,
        sources,
    })
}
