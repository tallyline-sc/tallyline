// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-environment game versions observed in successful UEX responses.

use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};

/// The recording time and its independent reliability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureInstant {
    /// A known or confirmed instant.
    Certain(Timestamp),
    /// A time that still needs confirmation.
    Uncertain(Timestamp),
}

/// A nonblank UEX game version whose spelling carries no ordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameVersion<'label>(&'label str);

/// A blank value represents an unpublished version.
#[derive(Debug, PartialEq, Eq)]
pub struct UnpublishedVersion;

impl<'label> GameVersion<'label> {
    /// Preserves the exact published label.
    ///
    /// # Errors
    /// Refuses empty and whitespace-only labels.
    pub fn new(label: &'label str) -> Result<Self, UnpublishedVersion> {
        if label.trim().is_empty() {
            return Err(UnpublishedVersion);
        }
        Ok(Self(label))
    }

    /// Returns the original UEX spelling.
    #[must_use]
    pub const fn as_str(self) -> &'label str {
        self.0
    }
}

/// Version evidence for a single capture, without a report-level user decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionAtCapture<'history> {
    /// The environment published no version.
    Unknown,
    /// Observations bracket a reliable instant with the same version.
    Certain(GameVersion<'history>),
    /// The capture follows the latest successful fetch.
    Provisional(GameVersion<'history>),
    /// The capture time or a version transition needs review.
    Uncertain {
        /// The preceding observation, or the first available label after missing evidence.
        version: GameVersion<'history>,
        /// The adjacent patch when the capture falls between two published versions.
        alternative: Option<GameVersion<'history>>,
    },
}

impl<'history> VersionAtCapture<'history> {
    /// Returns only the other side of a patch gap, independent of the current release.
    #[must_use]
    pub const fn alternative(self) -> Option<GameVersion<'history>> {
        match self {
            Self::Uncertain { alternative, .. } => alternative,
            Self::Unknown | Self::Certain(_) | Self::Provisional(_) => None,
        }
    }
}

/// An unusable game-versions observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationError {
    /// The endpoint and presence of a version pair disagree.
    InconsistentRefresh,
    /// The fetch predates the last accepted observation.
    EarlierFetch,
    /// A different value was already recorded at the same instant.
    ConflictingFetch,
}

struct Interval {
    first: Timestamp,
    last: Timestamp,
    version: Option<String>,
}

impl Interval {
    fn label(&self) -> Option<GameVersion<'_>> {
        self.version.as_deref().map(GameVersion)
    }
}

/// Consecutive version observations for LIVE and PTU, independent of the reference cache.
#[derive(Default)]
pub struct GameVersionHistory {
    live: Vec<Interval>,
    ptu: Vec<Interval>,
}

impl GameVersionHistory {
    /// Returns whether a successful fetch recorded both environments, including missing labels.
    #[must_use]
    pub fn has_observations(&self) -> bool {
        !self.live.is_empty()
    }

    /// Records both values from one successful fetch, preserving nonblank labels verbatim.
    ///
    /// # Errors
    /// Refuses backwards or conflicting times without changing either environment.
    pub fn observe(
        &mut self,
        fetched_at: Timestamp,
        live: &str,
        ptu: Option<&str>,
    ) -> Result<(), ObservationError> {
        let live = GameVersion::new(live).ok();
        let ptu = ptu.and_then(|label| GameVersion::new(label).ok());
        check_time(&self.live, fetched_at, live)?;
        check_time(&self.ptu, fetched_at, ptu)?;
        record(&mut self.live, fetched_at, live);
        record(&mut self.ptu, fetched_at, ptu);
        Ok(())
    }

    /// Returns the latest label, or none without observations or a published version.
    #[must_use]
    pub fn latest(&self, environment: UexEnvironment) -> Option<GameVersion<'_>> {
        self.latest_publication(environment).map(|(label, _)| label)
    }

    /// Returns the published label and the start of its latest uninterrupted run.
    #[must_use]
    pub fn latest_publication(
        &self,
        environment: UexEnvironment,
    ) -> Option<(GameVersion<'_>, Timestamp)> {
        let interval = self.intervals(environment).last()?;
        Some((interval.label()?, interval.first))
    }

    /// Returns true only if every observation of the first label precedes the second.
    #[must_use]
    pub fn observed_before(
        &self,
        environment: UexEnvironment,
        earlier: GameVersion<'_>,
        later: GameVersion<'_>,
    ) -> bool {
        let intervals = self.intervals(environment);
        let last = intervals
            .iter()
            .rfind(|entry| entry.label() == Some(earlier));
        let first = intervals.iter().find(|entry| entry.label() == Some(later));
        last.zip(first).is_some_and(|(a, b)| a.last < b.first)
    }

    fn intervals(&self, environment: UexEnvironment) -> &[Interval] {
        match environment {
            UexEnvironment::Live => &self.live,
            UexEnvironment::Ptu => &self.ptu,
        }
    }

    /// Dates a capture in its mapped environment, returning `None` until the first fetch.
    #[must_use]
    pub fn at_capture(
        &self,
        environment: UexEnvironment,
        instant: CaptureInstant,
    ) -> Option<VersionAtCapture<'_>> {
        let intervals = self.intervals(environment);
        let time = match instant {
            CaptureInstant::Certain(time) | CaptureInstant::Uncertain(time) => time,
        };
        let index = intervals.partition_point(|entry| entry.first <= time);
        let selected = index.saturating_sub(1);
        let entry = intervals.get(selected)?;
        let next = intervals.get(selected + 1);
        let Some(version) = entry.label() else {
            let label = next.and_then(Interval::label);
            return Some(label.map_or(VersionAtCapture::Unknown, |version| {
                VersionAtCapture::Uncertain {
                    version,
                    alternative: None,
                }
            }));
        };
        if time > entry.last
            && let Some(next) = next
        {
            return Some(VersionAtCapture::Uncertain {
                version,
                alternative: next.label(),
            });
        }
        if matches!(instant, CaptureInstant::Uncertain(_)) || time < entry.first {
            return Some(VersionAtCapture::Uncertain {
                version,
                alternative: None,
            });
        }
        if time <= entry.last {
            Some(VersionAtCapture::Certain(version))
        } else {
            Some(VersionAtCapture::Provisional(version))
        }
    }
}

fn check_time(
    intervals: &[Interval],
    time: Timestamp,
    version: Option<GameVersion<'_>>,
) -> Result<(), ObservationError> {
    let Some(last) = intervals.last() else {
        return Ok(());
    };
    if time < last.last {
        return Err(ObservationError::EarlierFetch);
    }
    if time == last.last && last.label() != version {
        return Err(ObservationError::ConflictingFetch);
    }
    Ok(())
}

fn record(intervals: &mut Vec<Interval>, time: Timestamp, version: Option<GameVersion<'_>>) {
    if let Some(last) = intervals.last_mut()
        && last.label() == version
    {
        last.last = time;
        return;
    }
    intervals.push(Interval {
        first: time,
        last: time,
        version: version.map(|label| label.as_str().to_owned()),
    });
}
