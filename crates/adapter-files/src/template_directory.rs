// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exclusive creation of a user-selected translation export directory.

use crate::api::model::PrivateArtifactError;
use crate::file_metadata;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

/// Creates a new en-GB folder below an existing absolute directory without linked ancestors.
///
/// # Errors
/// Refuses relative paths, parent traversal, device and share prefixes, links and existing targets.
/// The caller must choose a trusted parent that stays in place throughout the export.
pub fn create_template_directory(parent: &Path) -> Result<PathBuf, PrivateArtifactError> {
    if !parent.is_absolute() || !parent.components().all(valid_component) {
        return Err(PrivateArtifactError::Destination);
    }
    let mut directory = PathBuf::new();
    for component in parent.components() {
        directory.push(component);
        if matches!(component, Component::Prefix(_)) {
            continue;
        }
        let metadata =
            fs::symlink_metadata(&directory).map_err(|_| PrivateArtifactError::Destination)?;
        if !metadata.is_dir() || file_metadata::linked(&metadata) {
            return Err(PrivateArtifactError::Destination);
        }
    }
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

fn valid_component(component: Component<'_>) -> bool {
    match component {
        Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::Disk(_)),
        Component::RootDir => true,
        Component::Normal(name) => {
            if !cfg!(windows) {
                return true;
            }
            let bytes = name.as_encoded_bytes();
            !bytes.contains(&b':') && !matches!(bytes.last(), Some(b' ' | b'.'))
        }
        Component::ParentDir | Component::CurDir => false,
    }
}
