// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timestamp attribution at the stable metadata observation.

use std::time::SystemTime;

use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, ImportCutoff, LocalResolution,
};

use crate::file_metadata;
use crate::screenshot_name;

pub(super) enum TimeRefusal {
    Invalid,
    OutsideCutoff(CaptureTime),
}

/// Time evidence and cutoff frozen for a single folder candidate.
#[derive(Debug)]
pub struct FolderIntake {
    evidence: FolderTime,
    cutoff: ImportCutoff,
}

#[derive(Debug)]
pub(crate) struct FolderTime {
    resolution: Option<LocalResolution>,
    arrival: FileArrival,
    settings: CaptureTimeSettings,
}

impl FolderIntake {
    /// Resolves the recognised basename once without retaining the source path.
    #[must_use]
    pub fn new(
        basename: &str,
        arrival: FileArrival,
        cutoff: ImportCutoff,
        settings: CaptureTimeSettings,
        zone: &impl LocalTimeZone,
    ) -> Self {
        Self {
            evidence: FolderTime::new(basename, arrival, settings, zone),
            cutoff,
        }
    }

    pub(super) fn select(&self, modified: SystemTime) -> Result<CaptureTime, TimeRefusal> {
        let time = self.evidence.at(modified).ok_or(TimeRefusal::Invalid)?;
        if self.cutoff.admits(time) {
            Ok(time)
        } else {
            Err(TimeRefusal::OutsideCutoff(time))
        }
    }
}

impl FolderTime {
    pub(crate) fn new(
        basename: &str,
        arrival: FileArrival,
        settings: CaptureTimeSettings,
        zone: &impl LocalTimeZone,
    ) -> Self {
        Self {
            resolution: screenshot_name::screenshot_local_time(basename)
                .map(|local| zone.resolve(local)),
            arrival,
            settings,
        }
    }

    pub(crate) fn at(&self, modified: SystemTime) -> Option<CaptureTime> {
        Some(CaptureTime::from_resolution(
            self.resolution,
            file_metadata::timestamp(modified)?,
            self.arrival,
            self.settings,
        ))
    }
}
