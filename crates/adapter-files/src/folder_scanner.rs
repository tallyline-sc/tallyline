// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incremental discovery of candidate names without reading image data.

pub(crate) mod preview;

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs::{self, Metadata, ReadDir};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, FolderDepth, FolderSelection,
};

use tallyline_shared_kernel::api::model::FolderLocation;

use crate::file_metadata;
use crate::stable_file::folder::FolderTime;

/// A reportable folder failure without source paths or platform error text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderScanIssue {
    /// A cancelled scan provides no complete estimate.
    Cancelled,
    /// A configured root must be absolute.
    RelativeRoot,
    /// A link or Windows reparse point below the root was skipped.
    LinkSkipped,
    /// A candidate no longer resolves to its original location under the root.
    ChangedLocation,
    /// A matching file has an unrepresentable modification time.
    InvalidTime,
    /// The folder or one of its entries could not be inspected.
    Unavailable(ErrorKind),
}

impl From<io::Error> for FolderScanIssue {
    fn from(error: io::Error) -> Self {
        Self::Unavailable(error.kind())
    }
}

impl Display for FolderScanIssue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => formatter.write_str("folder scan cancelled"),
            Self::RelativeRoot => formatter.write_str("relative folder root"),
            Self::ChangedLocation => formatter.write_str("folder entry changed location"),
            Self::LinkSkipped => formatter.write_str("link skipped"),
            Self::InvalidTime => formatter.write_str("invalid modification time"),
            Self::Unavailable(kind) => write!(formatter, "folder entry unavailable ({kind})"),
        }
    }
}

impl Error for FolderScanIssue {}

struct Candidate {
    relative: PathBuf,
    metadata: Metadata,
}

impl Candidate {
    fn capture_time(
        &self,
        settings: CaptureTimeSettings,
        zone: &impl LocalTimeZone,
    ) -> Result<CaptureTime, FolderScanIssue> {
        let basename = self
            .relative
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        FolderTime::new(basename, FileArrival::Imported, settings, zone)
            .at(self.metadata.modified()?)
            .ok_or(FolderScanIssue::InvalidTime)
    }
}

/// Yields relative candidate names and individual lookup errors in filesystem order.
/// Opening a candidate requires separate authorisation against the folder.
pub struct FolderScanner<'a> {
    root: PathBuf,
    directories: Vec<ReadDir>,
    selection: &'a FolderSelection,
}

fn absolute_root(root: &Path) -> Result<PathBuf, FolderScanIssue> {
    if !root.is_absolute() {
        return Err(FolderScanIssue::RelativeRoot);
    }
    Ok(root.canonicalize()?)
}

pub(crate) fn configured_root(location: &FolderLocation) -> Result<PathBuf, FolderScanIssue> {
    let root = absolute_root(Path::new(location.as_os_str()))?;
    if root.as_os_str() != location.resolved() {
        return Err(FolderScanIssue::ChangedLocation);
    }
    Ok(root)
}

/// Records the selected spelling alongside the current absolute directory target.
///
/// # Errors
/// Rejects relative, inaccessible or non-directory roots.
pub fn resolve_folder_location(root: &Path) -> Result<FolderLocation, FolderScanIssue> {
    let resolved = absolute_root(root)?;
    if !unlinked_metadata(&resolved)?.is_dir() {
        return Err(FolderScanIssue::Unavailable(ErrorKind::NotADirectory));
    }
    FolderLocation::from_resolved(root.as_os_str().to_owned(), resolved.into_os_string())
        .ok_or(FolderScanIssue::Unavailable(ErrorKind::InvalidInput))
}

impl<'a> FolderScanner<'a> {
    /// Resolves the selected root once and opens its directory stream.
    ///
    /// # Errors
    /// Rejects a relative root or one that cannot be resolved or opened.
    pub fn start(root: &Path, selection: &'a FolderSelection) -> Result<Self, FolderScanIssue> {
        Self::open(absolute_root(root)?, selection)
    }

    /// Rechecks the configured target before opening a stream for preview or intake.
    ///
    /// # Errors
    /// Rejects unavailable folders and paths redirected since selection.
    pub fn for_location(
        location: &FolderLocation,
        selection: &'a FolderSelection,
    ) -> Result<Self, FolderScanIssue> {
        Self::open(configured_root(location)?, selection)
    }

    fn open(root: PathBuf, selection: &'a FolderSelection) -> Result<Self, FolderScanIssue> {
        unlinked_metadata(&root)?;
        let entries = fs::read_dir(&root)?;
        unlinked_metadata(&root)?;
        verify_location(&root)?;
        Ok(Self {
            root,
            directories: vec![entries],
            selection,
        })
    }

    /// Streams attributed times of the remaining candidates without opening image content.
    /// Each failure is reported separately so a preview can continue past a bad entry.
    pub fn import_times(
        mut self,
        settings: CaptureTimeSettings,
        zone: &impl LocalTimeZone,
    ) -> impl Iterator<Item = Result<CaptureTime, FolderScanIssue>> {
        std::iter::from_fn(move || self.next_until(&mut || false))
            .map(move |item| item?.capture_time(settings, zone))
    }

    fn checked_metadata(&self, relative: &Path) -> Result<Metadata, FolderScanIssue> {
        let mut current = self.root.clone();
        let mut metadata = unlinked_metadata(&current)?;
        for component in relative {
            current.push(component);
            metadata = unlinked_metadata(&current)?;
        }
        verify_location(&current)?;
        Ok(metadata)
    }

    fn discover(&mut self, path: &Path) -> Result<Option<Candidate>, FolderScanIssue> {
        let relative = path
            .strip_prefix(&self.root)
            .map_err(|_| FolderScanIssue::ChangedLocation)?;
        let metadata = self.checked_metadata(relative)?;
        if metadata.is_dir() && self.selection.depth() == FolderDepth::Recursive {
            let entries = fs::read_dir(path)?;
            if !self.checked_metadata(relative)?.is_dir() {
                return Err(FolderScanIssue::ChangedLocation);
            }
            self.directories.push(entries);
        } else if metadata.is_file()
            && relative
                .extension()
                .is_some_and(|suffix| self.selection.includes(suffix))
        {
            return Ok(Some(Candidate {
                relative: relative.to_path_buf(),
                metadata,
            }));
        }
        Ok(None)
    }

    pub(crate) fn next_name_until(
        &mut self,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Option<Result<PathBuf, FolderScanIssue>> {
        self.next_until(cancelled)
            .map(|item| item.map(|candidate| candidate.relative))
    }

    fn next_until(
        &mut self,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Option<Result<Candidate, FolderScanIssue>> {
        loop {
            if cancelled() {
                return Some(Err(FolderScanIssue::Cancelled));
            }
            let Some(entry) = self.directories.last_mut()?.next() else {
                self.directories.pop();
                continue;
            };
            match entry
                .map_err(FolderScanIssue::from)
                .and_then(|entry| self.discover(&entry.path()))
            {
                Ok(None) => continue,
                other => return other.transpose(),
            }
        }
    }
}

fn verify_location(path: &Path) -> Result<(), FolderScanIssue> {
    if path.canonicalize()? != path {
        return Err(FolderScanIssue::ChangedLocation);
    }
    Ok(())
}

fn unlinked_metadata(path: &Path) -> Result<Metadata, FolderScanIssue> {
    let metadata = path.symlink_metadata()?;
    if file_metadata::linked(&metadata) {
        return Err(FolderScanIssue::LinkSkipped);
    }
    Ok(metadata)
}

impl Iterator for FolderScanner<'_> {
    type Item = Result<PathBuf, FolderScanIssue>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_name_until(&mut || false)
    }
}
