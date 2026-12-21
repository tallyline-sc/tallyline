// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exclusive creation of a user-selected translation export directory.

use crate::api::model::PrivateArtifactError;
use std::fs;
use std::path::{Path, PathBuf};

/// Creates a new en-GB folder below an existing absolute directory without linked ancestors.
///
/// # Errors
/// Refuses relative paths, parent traversal, device and share prefixes, links and existing targets.
/// The caller must choose a trusted parent that stays in place throughout the export.
pub fn create_template_directory(parent: &Path) -> Result<PathBuf, PrivateArtifactError> {
    let mut directory = crate::export_directory::checked(parent)?;
    directory.push("en-GB");
    create_directory(&directory).map_err(PrivateArtifactError::from_creation)?;
    Ok(directory)
}

#[cfg(unix)]
fn create_directory(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
fn create_directory(path: &Path) -> std::io::Result<()> {
    fs::create_dir(path)
}
