// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-layout evidence for game versions observed in one environment.

use crate::confidence::Confidence;
use crate::layout_evaluation::{
    self, EvaluationError, FrozenBaseline, Measurement, ProfileKey, Validated,
};
use std::time::Duration;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::GameVersion;
use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};

/// Profile and published versions with usable evidence.
pub struct LayoutVersions<'a> {
    profile: ProfileKey,
    validated: Validated<'a>,
}

impl<'a> LayoutVersions<'a> {
    /// Starts with no measured baseline or accepted versions.
    #[must_use]
    pub fn unvalidated(profile: ProfileKey) -> Self {
        Self {
            profile,
            validated: Validated::default(),
        }
    }

    /// Accepts LIVE and PTU cohorts separately when both sides meet the combined baseline with complete uncapped data and no silent errors.
    ///
    /// # Errors
    /// Rejects unrepresentable totals or duplicate verified images with known versions in this profile.
    pub fn evaluate(
        baseline: FrozenBaseline,
        samples: &[Measurement<'a>],
    ) -> Result<Self, EvaluationError> {
        Ok(Self {
            profile: baseline.profile,
            validated: layout_evaluation::qualifying(&baseline, samples)?,
        })
    }

    /// Returns the exact layout to which the evidence applies.
    #[must_use]
    pub const fn profile(&self) -> ProfileKey {
        self.profile
    }

    /// Checks the current report version at the time of review.
    #[must_use]
    pub fn classify(
        &self,
        environment: UexEnvironment,
        version: GameVersion<'_>,
        history: &GameVersionHistory,
    ) -> VersionFinding {
        let list = match environment {
            UexEnvironment::Live => &self.validated.live,
            UexEnvironment::Ptu => &self.validated.ptu,
        };
        if list.contains(&version) {
            VersionFinding::Validated
        } else if list
            .iter()
            .any(|&validated| history.observed_before(environment, version, validated))
        {
            VersionFinding::ObservedEarlier
        } else {
            VersionFinding::UnvalidatedGameVersion
        }
    }
}

/// Version evidence for the selected layout and report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionFinding {
    /// The release data covers this version directly.
    Validated,
    /// Observations place the version before a measured one in this environment.
    ObservedEarlier,
    /// No version evidence permits an uncapped reading.
    UnvalidatedGameVersion,
}

impl VersionFinding {
    /// Limits a fused recognised value without lifting any other cap.
    #[must_use]
    pub fn cap(self, confidence: Confidence) -> Confidence {
        match self {
            Self::Validated | Self::ObservedEarlier => confidence,
            Self::UnvalidatedGameVersion => confidence.lower(Confidence::CONFIRM),
        }
    }

    /// Reports whether game-version evidence requires a full-size preview.
    #[must_use]
    pub fn requires_preview(self) -> bool {
        self != Self::Validated
    }
}

/// Non-persistent version-warning state for the current capture session.
pub struct VersionReviewSession {
    last_capture: Timestamp,
    maximum_gap: Duration,
    warning_acknowledged: bool,
}

impl VersionReviewSession {
    /// Starts a new session at the first capture with the configured maximum gap.
    #[must_use]
    pub const fn start(first_capture: Timestamp, maximum_gap: Duration) -> Self {
        Self {
            last_capture: first_capture,
            maximum_gap,
            warning_acknowledged: false,
        }
    }

    /// Records each consecutive capture, resetting the lift after a longer gap or reversed time.
    #[must_use]
    pub fn observe_capture(self, captured_at: Timestamp) -> Self {
        let continuous = captured_at
            .millis()
            .checked_sub(self.last_capture.millis())
            .is_some_and(|gap| gap <= self.maximum_gap.as_millis());
        Self {
            last_capture: captured_at,
            warning_acknowledged: self.warning_acknowledged && continuous,
            ..self
        }
    }

    /// Lifts only the version cap after explicit acknowledgement of the warning.
    #[must_use]
    pub fn acknowledge_version_warning(self) -> Self {
        Self {
            warning_acknowledged: true,
            ..self
        }
    }

    /// Applies the version cap to the fused score including all other confidence limits.
    #[must_use]
    pub fn apply(&self, finding: VersionFinding, confidence: Confidence) -> Confidence {
        if self.warning_acknowledged {
            confidence
        } else {
            finding.cap(confidence)
        }
    }
}
