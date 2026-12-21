// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private working-copy directories and atomic file publication.

use crate::private_artifact::{self, PrivateArtifactError};
use std::io::Write;
use std::path::{Path, PathBuf};
use tallyline_reporting::api::model::ImageHash;
use tallyline_workflows::api::WorkingCopyFailure;

const MAX_STAGING_ATTEMPTS: u64 = 1024;

pub(crate) fn digest_name(hash: ImageHash) -> String {
    let mut name = String::with_capacity(hash.bytes().len() * 2);
    for byte in hash.bytes() {
        name.push(hex_digit(byte >> 4));
        name.push(hex_digit(byte & 0x0f));
    }
    name
}

fn hex_digit(nibble: u8) -> char {
    char::from(if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + (nibble - 10)
    })
}

pub(crate) fn checked_parent(directory: &Path) -> Result<&Path, WorkingCopyFailure> {
    if !directory
        .components()
        .all(crate::export_directory::valid_component)
    {
        return Err(WorkingCopyFailure::Unavailable);
    }
    let parent = directory.parent().ok_or(WorkingCopyFailure::Unavailable)?;
    crate::export_directory::checked(parent).map_err(|_| WorkingCopyFailure::Unavailable)?;
    Ok(parent)
}

pub(crate) fn prepare_directory(directory: &Path) -> Result<(), WorkingCopyFailure> {
    checked_parent(directory)?;
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    match builder.create(directory) {
        Ok(()) => (),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(_) => return Err(WorkingCopyFailure::Unavailable),
    }
    check_directory(directory)
}

pub(crate) fn check_directory(directory: &Path) -> Result<(), WorkingCopyFailure> {
    crate::export_directory::checked(directory).map_err(|_| WorkingCopyFailure::Unavailable)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata =
            std::fs::symlink_metadata(directory).map_err(|_| WorkingCopyFailure::Unavailable)?;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(WorkingCopyFailure::Unavailable);
        }
    }
    Ok(())
}

pub(crate) fn pending_extension(extension: &str) -> bool {
    let Some((pid, attempt)) = extension
        .strip_suffix(".pending")
        .and_then(|s| s.split_once('-'))
    else {
        return false;
    };
    let (Ok(process), Ok(index)) = (pid.parse::<u32>(), attempt.parse::<u64>()) else {
        return false;
    };
    process != 0
        && index < MAX_STAGING_ATTEMPTS
        && !pid.starts_with(['+', '0'])
        && !attempt.starts_with('+')
        && (attempt == "0" || !attempt.starts_with('0'))
}

fn reserve(destination: &Path) -> Result<(PathBuf, std::fs::File), WorkingCopyFailure> {
    for attempt in 0..MAX_STAGING_ATTEMPTS {
        let pending =
            destination.with_extension(format!("{}-{attempt}.pending", std::process::id()));
        match private_artifact::create(&pending) {
            Ok(file) => return Ok((pending, file)),
            Err(PrivateArtifactError::AlreadyExists) => continue,
            Err(PrivateArtifactError::Destination | PrivateArtifactError::Write) => {
                return Err(WorkingCopyFailure::Unavailable);
            }
        }
    }
    Err(WorkingCopyFailure::Unavailable)
}

pub(crate) enum Publication {
    ReplaceConfirmedCrop,
    NewPair,
}

pub(crate) fn publish(
    destination: &Path,
    bytes: &[u8],
    mode: Publication,
) -> Result<(), WorkingCopyFailure> {
    let directory = destination
        .parent()
        .ok_or(WorkingCopyFailure::Unavailable)?;
    check_directory(directory)?;
    let (pending, mut file) = reserve(destination)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    check_directory(directory)?;
    let result = written.and_then(|()| match mode {
        Publication::ReplaceConfirmedCrop => std::fs::rename(&pending, destination),
        Publication::NewPair => std::fs::hard_link(&pending, destination),
    });
    if result.is_err() || matches!(mode, Publication::NewPair) {
        std::fs::remove_file(pending).map_err(|_| WorkingCopyFailure::Unavailable)?;
    }
    result.map_err(|error| {
        if matches!(mode, Publication::NewPair) && error.kind() == std::io::ErrorKind::AlreadyExists
        {
            WorkingCopyFailure::MissingOrChanged
        } else {
            WorkingCopyFailure::Unavailable
        }
    })?;
    #[cfg(unix)]
    std::fs::File::open(directory)
        .and_then(|file| file.sync_all())
        .map_err(|_| WorkingCopyFailure::Unavailable)?;
    Ok(())
}
