// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory checks for explicit local exports and template reads.

use crate::api::model::PrivateArtifactError;
use crate::file_metadata;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

pub(crate) fn checked(parent: &Path) -> Result<PathBuf, PrivateArtifactError> {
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
    Ok(directory)
}

pub(crate) fn valid_component(component: Component<'_>) -> bool {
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
