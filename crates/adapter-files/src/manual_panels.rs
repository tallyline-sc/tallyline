// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit inspection of two local panels without attachment persistence.

use crate::api::model::{AttachmentImageError, ImageIntakeSettings};
use crate::{export_directory, file_metadata, manual_attachment};
use sha2::{Digest, Sha256};
use std::path::Path;
use tallyline_shared_kernel::api::model::{CaptureId, ImageRaster};
use tallyline_workflows::api::model::{ManualPanels, PanelRefusal, PreparedPanels};

/// A local inspection failure without a filename or image.
#[derive(Debug)]
pub enum PanelFileError {
    /// The full source could not be decoded at its original resolution.
    Input(AttachmentImageError),
    /// The selected areas cannot produce two masked panels.
    Selection(PanelRefusal),
}

/// Failure to reopen the exact bytes for a local queue inspection.
#[derive(Debug)]
pub enum PanelSourceError {
    /// The original is missing, unsupported or outside the full-resolution budget.
    Input(AttachmentImageError),
    /// The file contents differ from the original capture.
    Changed,
}

/// Reads the registered source for local processing on the image worker.
///
/// # Errors
/// Rejects a changed digest before decoding or returning any pixels.
pub fn read_panel_source(path: &Path, id: CaptureId) -> Result<ImageRaster, PanelSourceError> {
    let settings = ImageIntakeSettings::default();
    let bytes = checked_bytes(path, &settings).map_err(PanelSourceError::Input)?;
    if CaptureId::from_sha256(Sha256::digest(&bytes).into()) != id {
        return Err(PanelSourceError::Changed);
    }
    manual_attachment::decode_source(&bytes, &settings).map_err(PanelSourceError::Input)
}

/// Reads a user-selected file and returns only its masked panels.
///
/// # Errors
/// Refuses unsupported paths, unavailable or reduced images and invalid selections.
pub fn prepare_manual_panel_file(
    path: &Path,
    selection: ManualPanels,
) -> Result<PreparedPanels, PanelFileError> {
    let settings = ImageIntakeSettings::default();
    let bytes = checked_bytes(path, &settings).map_err(PanelFileError::Input)?;
    let raster =
        manual_attachment::decode_source(&bytes, &settings).map_err(PanelFileError::Input)?;
    drop(bytes);
    selection
        .preview(&raster)
        .map_err(PanelFileError::Selection)
}

fn checked_bytes(
    path: &Path,
    settings: &ImageIntakeSettings,
) -> Result<Vec<u8>, AttachmentImageError> {
    let parent = path.parent().ok_or(AttachmentImageError::FileUnavailable)?;
    if !path.components().all(export_directory::valid_component)
        || export_directory::checked(parent).is_err()
        || !std::fs::symlink_metadata(path).is_ok_and(|meta| file_metadata::regular_file(&meta))
    {
        return Err(AttachmentImageError::FileUnavailable);
    }
    manual_attachment::read_source(path, settings).map(|(bytes, _)| bytes)
}
