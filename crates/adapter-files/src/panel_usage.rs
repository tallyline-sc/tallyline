// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Metadata-only accounting for private OCR files.

use crate::{crop_directory, export_directory, panel_copies};
use PanelCopyFailure::Unavailable;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use tallyline_reporting::api::model::ImageHash;
use tallyline_workflows::api::model::{
    PanelCopyFailure, PanelFootprint, PanelReserve, PanelSpace, PanelUsage,
};

/// Checks the target volume without creating folders or retaining measurements.
pub fn ocr_panel_space(
    data: &Path,
    reserve: PanelReserve,
    write_bytes: u64,
    available: impl FnOnce(&Path) -> Option<u64>,
) -> PanelSpace {
    let directory = data.join("panels");
    let target = match existing_directory(data, &directory) {
        Ok(true) => &directory,
        Ok(false) => data,
        Err(_) => return PanelSpace::Unknown,
    };
    PanelSpace::for_write(available(target), reserve.bytes(), write_bytes)
}

fn existing_directory(data: &Path, directory: &Path) -> Result<bool, PanelCopyFailure> {
    export_directory::checked(data).map_err(|_| Unavailable)?;
    match fs::symlink_metadata(directory) {
        Ok(_) => crop_directory::check_directory(directory)
            .map(|()| true)
            .map_err(|_| Unavailable),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Unavailable),
    }
}

/// Counts existing masked pairs without reading their contents or changing the directory.
///
/// # Errors
/// Refuses an unsafe directory, interrupted scan or unrepresentable result.
pub fn ocr_panel_usage(
    data: &Path,
    mut owners: HashSet<ImageHash>,
    mut cancelled: impl FnMut() -> bool,
) -> Result<PanelUsage, PanelCopyFailure> {
    if cancelled() {
        return Err(Unavailable);
    }
    let directory = data.join("panels");
    let mut usage = PanelUsage::default();
    if !existing_directory(data, &directory)? {
        return finish(usage, owners.len(), cancelled);
    }
    for entry in fs::read_dir(&directory).map_err(|_| Unavailable)? {
        if cancelled() {
            return Err(Unavailable);
        }
        let entry = entry.map_err(|_| Unavailable)?;
        account(&entry, &mut owners, &mut usage)?;
    }
    finish(usage, owners.len(), cancelled)
}

fn finish(
    mut usage: PanelUsage,
    missing: usize,
    mut cancelled: impl FnMut() -> bool,
) -> Result<PanelUsage, PanelCopyFailure> {
    if cancelled() {
        return Err(Unavailable);
    }
    usage.missing = missing;
    Ok(usage)
}

fn account(
    entry: &fs::DirEntry,
    owners: &mut HashSet<ImageHash>,
    usage: &mut PanelUsage,
) -> Result<(), PanelCopyFailure> {
    let name = entry.file_name();
    let Some((digest, extension)) = name.to_str().and_then(pair_name) else {
        return Ok(());
    };
    let metadata = || entry.metadata().map_err(|_| Unavailable);
    let (group, length) = match extension {
        "pair" => {
            let group = if owners.remove(&digest) {
                &mut usage.open
            } else {
                &mut usage.unassigned
            };
            (
                group,
                metadata().and_then(|meta| panel_copies::pair_length(&meta)),
            )
        }
        ext if crop_directory::pending_extension(ext) => (
            &mut usage.pending,
            metadata().and_then(|meta| panel_copies::pending_length(&meta)),
        ),
        _ => return Ok(()),
    };
    match length {
        Ok(bytes) => include(group, bytes)?,
        Err(_) => usage.unavailable = usage.unavailable.checked_add(1).ok_or(Unavailable)?,
    }
    Ok(())
}

fn include(group: &mut PanelFootprint, bytes: u64) -> Result<(), PanelCopyFailure> {
    group.files = group.files.checked_add(1).ok_or(Unavailable)?;
    group.bytes = group.bytes.checked_add(bytes).ok_or(Unavailable)?;
    Ok(())
}

fn pair_name(name: &str) -> Option<(ImageHash, &str)> {
    let (raw, extension) = name.split_once('.')?;
    if raw.len() != 2 * panel_copies::DIGEST_BYTES
        || !raw
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    let mut bytes = [0; panel_copies::DIGEST_BYTES];
    let (pairs, _) = raw.as_bytes().as_chunks::<2>();
    for (out, digits) in bytes.iter_mut().zip(pairs) {
        *out = u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    }
    Some((ImageHash::new(bytes), extension))
}
