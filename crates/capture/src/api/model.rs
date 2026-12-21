// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source, attribution and certainty of a capture.

pub use crate::capture_folders::{CaptureFolders, FolderChangeError};
pub use crate::capture_time::{
    CaptureTime, CaptureTimeSettings, CaptureTimeSource, FileArrival, InvalidCaptureTimeSettings,
};

pub use crate::folder_selection::{FolderDepth, FolderSelection, InvalidExtension};
pub use crate::import_cutoff::{ImportCutoff, ImportPreview};
pub use crate::watched_folder::{CatchUp, ImportMode, WatchMethod, WatchedFolder};

pub use crate::folder_environment::{
    CaptureOrigin, EnvironmentChoice, EnvironmentSource, FolderAssignment, FolderEvidence,
    FrozenAssignment, ImportedCapture, PendingEnvironment, PendingReason, ReadyCapture,
};

use tallyline_shared_kernel::api::model::Timestamp;

/// The result of applying system time zone rules to a local second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalResolution {
    /// Exactly one offset applies.
    Unique(Timestamp),
    /// Two offsets apply. Candidate order is immaterial.
    Overlap {
        /// One possible instant.
        first: Timestamp,
        /// The other possible instant.
        second: Timestamp,
    },
    /// The local clock skipped this time.
    Gap,
    /// No reliable zone rules or representable instant are available.
    Unavailable,
}
