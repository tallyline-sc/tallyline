// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared extension and depth rules for folder intake.

use std::error::Error;
use std::ffi::OsStr;
use std::fmt::{self, Display, Formatter};

const DEFAULT_EXTENSIONS: [&str; 4] = ["bmp", "jpeg", "jpg", "png"];
const HDR_EXTENSIONS: [&str; 5] = ["jxr", "avif", "exr", "heic", "heif"];

/// Which directories are part of the selected folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderDepth {
    /// Examine immediate children only.
    Direct,
    /// Include nested directories under the selected root.
    Recursive,
}

/// A suffix was empty, padded or contained a dot, separator or NUL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidExtension;

impl Display for InvalidExtension {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid folder extension")
    }
}

impl Error for InvalidExtension {}

/// Filename and subdirectory policy shared by preview, import and monitoring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderSelection {
    depth: FolderDepth,
    extensions: Vec<String>,
}

impl FolderSelection {
    /// Includes PNG, JPEG, BMP and all reportable HDR container extensions.
    #[must_use]
    pub fn new(depth: FolderDepth) -> Self {
        Self {
            depth,
            extensions: DEFAULT_EXTENSIONS.into_iter().map(String::from).collect(),
        }
    }

    /// Replaces the default suffixes while keeping all HDR containers reportable.
    ///
    /// # Errors
    /// Rejects empty or padded suffixes, dots, separators and NUL.
    pub fn with_extensions(
        depth: FolderDepth,
        extensions: &[&str],
    ) -> Result<Self, InvalidExtension> {
        let mut selected = Vec::with_capacity(extensions.len());
        for &suffix in extensions {
            if suffix.is_empty()
                || suffix.trim() != suffix
                || suffix.contains(['.', '/', '\\', '\0'])
            {
                return Err(InvalidExtension);
            }
            selected.push(suffix.to_ascii_lowercase());
        }
        selected.sort_unstable();
        selected.dedup();
        Ok(Self {
            depth,
            extensions: selected,
        })
    }

    /// Returns the requested traversal depth.
    #[must_use]
    pub const fn depth(&self) -> FolderDepth {
        self.depth
    }

    /// Reports whether the explicit suffixes match the default set.
    #[must_use]
    pub fn uses_default_extensions(&self) -> bool {
        self.extensions == DEFAULT_EXTENSIONS
    }

    /// Returns the selected suffixes without implicit HDR additions.
    #[must_use]
    pub fn extensions(&self) -> &[String] {
        &self.extensions
    }

    /// Tests one suffix without the dot, preserving non-Unicode native filenames.
    #[must_use]
    pub fn includes(&self, suffix: &OsStr) -> bool {
        self.extensions
            .iter()
            .map(String::as_str)
            .chain(HDR_EXTENSIONS)
            .any(|ext| suffix.eq_ignore_ascii_case(ext))
    }
}
