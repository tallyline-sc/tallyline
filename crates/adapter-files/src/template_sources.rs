// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded local reads for the message files of an exported language template.

use crate::{export_directory, file_metadata};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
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
            if !regular_file(&metadata) {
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
        let metadata = fs::symlink_metadata(&path).map_err(|_| TemplateReadError::File)?;
        if !regular_file(&metadata) {
            return Err(TemplateReadError::File);
        }
        let length = metadata.len();
        if length > limit {
            return Err(TemplateReadError::Limit);
        }
        let mut source = String::new();
        let file = File::open(path).map_err(|_| TemplateReadError::File)?;
        let opened = file.metadata().map_err(|_| TemplateReadError::File)?;
        if !regular_file(&opened) || opened.len() != length {
            return Err(TemplateReadError::File);
        }
        let size = file
            .take(length + 1)
            .read_to_string(&mut source)
            .map_err(|_| TemplateReadError::File)?;
        if u64::try_from(size) != Ok(length) {
            return Err(TemplateReadError::File);
        }
        self.remaining -= length;
        Ok(source)
    }
}

fn regular_file(metadata: &fs::Metadata) -> bool {
    metadata.is_file() && !file_metadata::linked(metadata)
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
