// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Time attribution for an incoming capture.

use crate::api::LocalTimeZone;
use crate::api::model::LocalResolution;
use std::time::Duration;
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

/// How Tallyline first encountered a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileArrival {
    /// A manual import or catch-up scan without a live sighting.
    Imported,
    /// A file observed appearing while the watcher was active.
    Watched {
        /// Time of first sighting, before waiting for a stable file.
        first_seen: Timestamp,
    },
}

/// Origin of the selected instant, independent of its certainty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureTimeSource {
    /// Local time encoded in a recognised screenshot name.
    FileName,
    /// File system modification time.
    FileMtime,
    /// Change detected during clipboard monitoring.
    ClipboardEvent,
    /// Manual paste or image drop without a file.
    PasteTime,
    /// A time entered or confirmed by the user.
    User,
}

/// Time attribution policy for file imports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureTimeSettings {
    file_name: Duration,
    live: Duration,
}

const DEFAULT_TOLERANCE: Duration = Duration::from_secs(120);

/// Which time tolerance is outside the permitted millisecond range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidCaptureTimeSettings {
    /// The filename tolerance is invalid.
    FileName,
    /// The live watcher tolerance is invalid.
    LiveSighting,
}

impl CaptureTimeSettings {
    /// Sets the filename and live sighting limits in whole milliseconds from zero to two minutes.
    ///
    /// Both default to two minutes.
    ///
    /// # Errors
    /// Identifies the first limit above two minutes or with fractional milliseconds.
    pub fn new(file_name: Duration, live: Duration) -> Result<Self, InvalidCaptureTimeSettings> {
        let valid =
            |d: Duration| d <= DEFAULT_TOLERANCE && d.subsec_nanos().is_multiple_of(1_000_000);
        if !valid(file_name) {
            return Err(InvalidCaptureTimeSettings::FileName);
        }
        if !valid(live) {
            return Err(InvalidCaptureTimeSettings::LiveSighting);
        }
        Ok(Self { file_name, live })
    }

    fn resolve_name(self, local: LocalResolution, modified: Timestamp) -> Option<CaptureInstant> {
        let tolerance = self.file_name.as_millis();
        let instant = match local {
            LocalResolution::Unique(at) => CaptureInstant::Certain(at),
            LocalResolution::Overlap { first, second } => {
                let (early, late) = (first.min(second), first.max(second));
                let distance = |at: Timestamp| at.millis().abs_diff(modified.millis());
                let nearer = distance(late) < distance(early) && distance(late) <= tolerance;
                CaptureInstant::Uncertain(if nearer { late } else { early })
            }
            LocalResolution::Gap | LocalResolution::Unavailable => return None,
        };
        (timestamp(instant)
            .millis()
            .saturating_sub(modified.millis())
            <= tolerance)
            .then_some(instant)
    }
}

impl Default for CaptureTimeSettings {
    fn default() -> Self {
        Self {
            file_name: DEFAULT_TOLERANCE,
            live: DEFAULT_TOLERANCE,
        }
    }
}

/// A timestamp with its provenance and need for confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureTime {
    source: CaptureTimeSource,
    instant: CaptureInstant,
}

impl CaptureTime {
    /// Restores a stored instant only if its certainty is possible for the recorded source.
    #[must_use]
    pub fn reconstitute(source: CaptureTimeSource, instant: CaptureInstant) -> Option<Self> {
        let valid = match source {
            CaptureTimeSource::FileName | CaptureTimeSource::FileMtime => true,
            CaptureTimeSource::ClipboardEvent | CaptureTimeSource::User => {
                matches!(instant, CaptureInstant::Certain(_))
            }
            CaptureTimeSource::PasteTime => matches!(instant, CaptureInstant::Uncertain(_)),
        };
        valid.then_some(Self { source, instant })
    }

    /// Resolves a recognised local filename time, or uses modification and arrival evidence.
    #[must_use]
    pub fn from_file(
        file_name: Option<CivilTime>,
        modified: Timestamp,
        arrival: FileArrival,
        zone: &impl LocalTimeZone,
        settings: CaptureTimeSettings,
    ) -> Self {
        Self::from_resolution(
            file_name.map(|local| zone.resolve(local)),
            modified,
            arrival,
            settings,
        )
    }

    /// Combines the filename resolution with the latest stable file observation.
    #[must_use]
    pub fn from_resolution(
        resolution: Option<LocalResolution>,
        modified: Timestamp,
        arrival: FileArrival,
        settings: CaptureTimeSettings,
    ) -> Self {
        let Some(local) = resolution else {
            return Self::from_modification(modified, arrival, settings.live);
        };
        let Some(instant) = settings.resolve_name(local, modified) else {
            return Self::uncertain_file(modified);
        };
        Self {
            source: CaptureTimeSource::FileName,
            instant,
        }
    }

    fn from_modification(modified: Timestamp, arrival: FileArrival, live: Duration) -> Self {
        if let FileArrival::Watched { first_seen } = arrival
            && first_seen.millis().abs_diff(modified.millis()) <= live.as_millis()
        {
            return Self {
                source: CaptureTimeSource::FileMtime,
                instant: CaptureInstant::Certain(modified),
            };
        }
        Self::uncertain_file(modified)
    }

    fn uncertain_file(modified: Timestamp) -> Self {
        Self {
            source: CaptureTimeSource::FileMtime,
            instant: CaptureInstant::Uncertain(modified),
        }
    }

    /// Dates a change at the moment clipboard monitoring detects it.
    #[must_use]
    pub fn clipboard_event(clock: &impl Clock) -> Self {
        Self {
            source: CaptureTimeSource::ClipboardEvent,
            instant: CaptureInstant::Certain(clock.now()),
        }
    }

    /// Records a paste or fileless drop whose original capture time is unknown.
    #[must_use]
    pub fn paste(clock: &impl Clock) -> Self {
        Self {
            source: CaptureTimeSource::PasteTime,
            instant: CaptureInstant::Uncertain(clock.now()),
        }
    }

    /// Confirms the shown time or an earlier one. A later choice returns `None`.
    #[must_use]
    pub fn confirm(self, chosen: Timestamp) -> Option<Self> {
        (chosen <= self.timestamp()).then_some(Self {
            source: CaptureTimeSource::User,
            instant: CaptureInstant::Certain(chosen),
        })
    }

    /// Returns the instant used for import cutoffs, grouping and sessions, including uncertain times.
    #[must_use]
    pub fn timestamp(self) -> Timestamp {
        timestamp(self.instant)
    }

    /// Returns the evidence that supplied the selected timestamp.
    #[must_use]
    pub const fn source(self) -> CaptureTimeSource {
        self.source
    }

    /// Returns the timestamp with its reliability for game version lookup.
    #[must_use]
    pub const fn instant(self) -> CaptureInstant {
        self.instant
    }
}

pub(crate) fn timestamp(instant: CaptureInstant) -> Timestamp {
    let (CaptureInstant::Certain(at) | CaptureInstant::Uncertain(at)) = instant;
    at
}
