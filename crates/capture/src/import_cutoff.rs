// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission by the attributed capture time of a folder candidate.

use crate::capture_time::{self, CaptureTime};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{ObservationAgeSettings, Timestamp};

/// A fixed lower bound for files discovered in a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportCutoff(Option<Timestamp>);

impl ImportCutoff {
    /// Freezes the release age limit at folder creation, or returns None for a pre-epoch bound.
    #[must_use]
    pub fn for_new_folder(clock: &impl Clock) -> Option<Self> {
        ObservationAgeSettings::hard_cutoff(clock.now()).map(Self::newer_than)
    }

    /// Requires a capture strictly after the selected timestamp.
    #[must_use]
    pub const fn newer_than(instant: Timestamp) -> Self {
        Self(Some(instant))
    }

    /// Includes older files when explicitly requested, without changing release limits.
    #[must_use]
    pub const fn include_older() -> Self {
        Self(None)
    }

    /// Returns the exclusive lower bound or None if older candidates were explicitly included.
    #[must_use]
    pub const fn lower_bound(self) -> Option<Timestamp> {
        self.0
    }

    /// Checks the attributed time without changing its certainty.
    #[must_use]
    pub fn admits(self, capture: CaptureTime) -> bool {
        self.0.is_none_or(|bound| capture.timestamp() > bound)
    }

    /// Starts a time-only estimate without registering or decoding any candidates.
    #[must_use]
    pub const fn preview(self) -> ImportPreview {
        ImportPreview {
            cutoff: self,
            eligible: 0,
            skipped: 0,
            oldest_skipped: None,
        }
    }
}

/// Candidate counts at a fixed cutoff, before deduplication and image validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportPreview {
    cutoff: ImportCutoff,
    eligible: u64,
    skipped: u64,
    oldest_skipped: Option<CaptureInstant>,
}

impl ImportPreview {
    /// Counts a candidate, retaining uncertainty if the earliest excluded times tie.
    #[must_use]
    pub fn observe(self, time: CaptureTime) -> Self {
        if self.cutoff.admits(time) {
            return Self {
                eligible: self.eligible.saturating_add(1),
                ..self
            };
        }
        let oldest = self.oldest_skipped.filter(|&oldest| {
            let at = capture_time::timestamp(oldest);
            at < time.timestamp()
                || at == time.timestamp() && matches!(oldest, CaptureInstant::Uncertain(_))
        });
        Self {
            skipped: self.skipped.saturating_add(1),
            oldest_skipped: oldest.or(Some(time.instant())),
            ..self
        }
    }

    /// Returns the fixed, exclusive time bound of this estimate.
    #[must_use]
    pub const fn lower_bound(&self) -> Option<Timestamp> {
        self.cutoff.lower_bound()
    }

    /// Returns the number of candidates that pass the time filter.
    #[must_use]
    pub const fn eligible(&self) -> u64 {
        self.eligible
    }

    /// Returns the number of candidates at or before the cutoff.
    #[must_use]
    pub const fn skipped(&self) -> u64 {
        self.skipped
    }

    /// Returns the earliest excluded time and whether it needs confirmation.
    #[must_use]
    pub const fn oldest_skipped(&self) -> Option<CaptureInstant> {
        self.oldest_skipped
    }
}
