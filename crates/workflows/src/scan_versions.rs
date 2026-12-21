// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-source dating for a report before version confirmation.

use crate::api::model::{OcrDraft, OcrVersion};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{
    EnvironmentMapping, GameVersion, UnpublishedVersion, VersionAtCapture,
};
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

/// How the latest successful observation relates to the saved report evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionComparison<'history> {
    /// No successful version fetch has reached the queue.
    Waiting,
    /// The latest response gives no label for the report's environment.
    Unpublished,
    /// The saved evidence cannot be reduced to one label and target.
    Unresolved,
    /// The saved label matches, without conferring release authority.
    Matches,
    /// A different label is current in the frozen environment.
    Changed(GameVersion<'history>),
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
        GroupVersion::assess(self.sources.iter().map(|source| source.version))
    }
}

impl OcrVersion {
    /// Borrows the saved evidence without consulting later observations.
    ///
    /// # Errors
    /// Returns an error if a stored label is blank.
    pub fn at_save(&self) -> Result<VersionAtCapture<'_>, UnpublishedVersion> {
        Ok(match self {
            Self::Certain(text) => VersionAtCapture::Certain(GameVersion::new(text)?),
            Self::Provisional(text) => VersionAtCapture::Provisional(GameVersion::new(text)?),
            Self::Uncertain(text, alternative) => VersionAtCapture::Uncertain {
                version: GameVersion::new(text)?,
                alternative: alternative.as_deref().map(GameVersion::new).transpose()?,
            },
            Self::Unknown => VersionAtCapture::Unknown,
        })
    }
}

impl<I> OcrDraft<I> {
    /// Combines all saved page and correction evidence. Missing or blank labels block attribution.
    #[must_use]
    pub fn saved_version(&self) -> GroupVersion<'_> {
        if self.pages.is_empty() {
            return GroupVersion::Unknown;
        }
        let pages = self.pages.iter().map(|page| &page.version);
        let earlier = self.review.earlier.iter().map(|entry| &entry.version);
        GroupVersion::assess(
            pages
                .chain(earlier)
                .map(|version| version.at_save().unwrap_or(VersionAtCapture::Unknown)),
        )
    }
}

impl<'history> GroupVersion<'history> {
    fn assess(versions: impl Iterator<Item = VersionAtCapture<'history>>) -> Self {
        let mut common = None;
        let mut provisional = false;
        let mut uncertain = false;
        for version in versions {
            let label = match version {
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
    in_environment(group, mapping.environment(group.environment()), history)
}

pub(crate) fn in_environment<'history>(
    group: &ReportGroup,
    environment: UexEnvironment,
    history: &'history GameVersionHistory,
) -> Option<ScanVersions<'history>> {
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
