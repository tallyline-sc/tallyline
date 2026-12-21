// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded local reads for the message files of an exported language template.

use crate::file_metadata::TextError;
use crate::{export_directory, file_metadata};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 64;
const MAX_TEMPLATE_BYTES: u64 = 512 * 1024;

/// A checked source folder with a fixed set of unread areas and a shared byte budget.
pub struct TemplateSources {
    directory: PathBuf,
    areas: BTreeSet<&'static str>,
    remaining: u64,
}

impl TemplateSources {
    /// Accepts an absolute local folder containing only template files.
    /// The caller supplies the embedded area names and keeps the folder stable during checks.
    ///
    /// # Errors
    /// Refuses links, traversal, extra entries, duplicate names and unsupported file types.
    pub fn open(
        path: &Path,
        expected: impl Iterator<Item = &'static str>,
    ) -> Result<Self, TemplateReadError> {
        let directory = export_directory::checked(path).map_err(|_| TemplateReadError::Folder)?;
        let mut allowed = BTreeSet::from(["LICENSE", "language.toml"]);
        for name in expected {
            if allowed.len() >= MAX_FILES || !allowed.insert(name) {
                return Err(TemplateReadError::Folder);
            }
        }
        let mut areas = BTreeSet::new();
        for entry in fs::read_dir(&directory).map_err(|_| TemplateReadError::Folder)? {
            let item = entry.map_err(|_| TemplateReadError::Folder)?;
            let name = item.file_name();
            let known = name
                .to_str()
                .and_then(|name| allowed.take(name))
                .ok_or(TemplateReadError::Folder)?;
            let metadata =
                fs::symlink_metadata(item.path()).map_err(|_| TemplateReadError::Folder)?;
            if !file_metadata::regular_file(&metadata) {
                return Err(TemplateReadError::Folder);
            }
            if known.ends_with(".ftl") {
                areas.insert(known);
            }
        }
        Ok(Self {
            directory,
            areas,
            remaining: MAX_TEMPLATE_BYTES,
        })
    }

    /// Reads an expected Fluent area at most once without following a listed link.
    ///
    /// # Errors
    /// Returns only closed failure reasons. Paths and contents stay private.
    pub fn read(&mut self, name: &str, max_bytes: u64) -> Result<String, TemplateReadError> {
        let area = self.areas.take(name).ok_or(TemplateReadError::Missing)?;
        let path = self.directory.join(area);
        let limit = max_bytes.min(self.remaining);
        let source = file_metadata::read_text(&path, limit).map_err(|error| match error {
            TextError::File => TemplateReadError::File,
            TextError::Limit => TemplateReadError::Limit,
        })?;
        self.remaining -= u64::try_from(source.len()).map_err(|_| TemplateReadError::Limit)?;
        Ok(source)
    }
}

/// A template read failed before message validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemplateReadError {
    /// Invalid directory layout or unavailable folder.
    Folder,
    /// The requested area is absent or has already been read.
    Missing,
    /// The source is unavailable, changed size or contains invalid UTF-8.
    File,
    /// An area or the complete edit exceeds the accepted byte budget.
    Limit,
}
