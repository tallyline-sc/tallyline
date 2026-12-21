// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local input metadata checks and bounded reads of regular text files.

use std::fs::{self, File, Metadata};
use std::io::Read;
use std::path::Path;
use std::time::SystemTime;
use tallyline_shared_kernel::api::model::Timestamp;

/// Converts an observed file time to whole Unix milliseconds.
pub(crate) fn timestamp(modified: SystemTime) -> Option<Timestamp> {
    let elapsed = modified.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Timestamp::from_seconds(0).checked_add(elapsed)
}

/// Identifies a symbolic link or Windows reparse point.
pub(crate) fn linked(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

pub(crate) fn regular_file(metadata: &Metadata) -> bool {
    metadata.is_file() && !linked(metadata)
}

pub(crate) enum TextError {
    File,
    Limit,
}

pub(crate) fn read_text(path: &Path, limit: u64) -> Result<String, TextError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| TextError::File)?;
    if !regular_file(&metadata) {
        return Err(TextError::File);
    }
    let length = metadata.len();
    if length > limit {
        return Err(TextError::Limit);
    }
    let mut source = String::new();
    let file = File::open(path).map_err(|_| TextError::File)?;
    let opened = file.metadata().map_err(|_| TextError::File)?;
    if !regular_file(&opened) || opened.len() != length {
        return Err(TextError::File);
    }
    let size = file
        .take(length.saturating_add(1))
        .read_to_string(&mut source)
        .map_err(|_| TextError::File)?;
    if u64::try_from(size) != Ok(length) {
        return Err(TextError::File);
    }
    Ok(source)
}
