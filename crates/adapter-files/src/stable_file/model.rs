// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable-file decoding settings and intake results.

use std::time::{Duration, SystemTime};

use tallyline_capture::api::model::CaptureTime;
use tallyline_shared_kernel::api::model::CaptureId;

use super::StableFileGate;
use super::register::FileStatus;
use super::schedule::DEADLINE;
use crate::image_intake::model::{ImageIntakeSettings, SetAsideReason};

/// Decoding limits and quiet period for a watched file. The default quiet period is 750 ms.
#[derive(Clone, Copy, Debug)]
pub struct StableFileSettings {
    pub(super) quiet: Duration,
    pub(super) limits: ImageIntakeSettings,
}

/// The quiet period leaves no time for an intake observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidQuietPeriod;

impl StableFileSettings {
    /// Selects a nonzero quiet period shorter than the 30-second intake deadline.
    ///
    /// # Errors
    /// Rejects zero or a duration at least as long as the deadline.
    pub fn new(quiet: Duration, limits: ImageIntakeSettings) -> Result<Self, InvalidQuietPeriod> {
        if quiet.is_zero() || quiet >= DEADLINE {
            return Err(InvalidQuietPeriod);
        }
        Ok(Self { quiet, limits })
    }
}

impl Default for StableFileSettings {
    fn default() -> Self {
        Self {
            quiet: Duration::from_millis(750),
            limits: ImageIntakeSettings::default(),
        }
    }
}

/// Identity of the bytes inspected through one open handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    /// Digest of the encoded source bytes.
    pub id: CaptureId,
    /// Length of the encoded image in bytes.
    pub size: u64,
    /// Last modification time of the source.
    pub modified: SystemTime,
}

/// A rejected file and the identity of its bytes, when available.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRefusal {
    /// Reason to show or map to a local message.
    pub reason: SetAsideReason,
    /// Absent if the file exceeded the byte limit or could not be read reliably.
    pub fingerprint: Option<FileFingerprint>,
}

impl From<SetAsideReason> for FileRefusal {
    fn from(reason: SetAsideReason) -> Self {
        Self {
            reason,
            fingerprint: None,
        }
    }
}

/// Progress of a single intake attempt.
pub enum FileIntake {
    /// A later observation is needed before admission.
    Waiting {
        /// The open handle and observation history for the next poll.
        gate: StableFileGate,
        /// Earliest useful elapsed time for another poll.
        retry_at: Duration,
    },
    /// A full decode succeeded and its raster was discarded.
    Checked {
        /// Stable source identity to commit with the capture.
        file: FileFingerprint,
        /// Attributed time for a folder import.
        time: Option<CaptureTime>,
        /// Monotonic time of the last successful observation.
        checked_at: Duration,
    },
    /// The attributed time is at or before the folder's cutoff.
    OutsideCutoff(CaptureTime),
    /// The intake worker stopped before publishing a result.
    Cancelled,
    /// The file's timestamp is outside the supported Unix range.
    InvalidTime,
    /// An earlier attempt imported these bytes or recorded a terminal failure.
    Skipped {
        /// Fingerprint of the current open file.
        file: FileFingerprint,
        /// Status recorded for the content hash.
        status: FileStatus,
    },
    /// The open handle does not identify a regular file.
    NotRegular,
    /// Supplied elapsed time moved backwards.
    ClockRegressed,
    /// The time budget ran out during an admission attempt.
    TimedOut,
    /// The file did not become stable within the intake budget.
    Unstable,
    /// A file could not be admitted.
    SetAside(FileRefusal),
}
