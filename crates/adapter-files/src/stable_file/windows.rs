// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows handle ownership for one folder admission.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf, Prefix};

use sha2::{Digest, Sha256};
use tallyline_capture::api::model::WatchedFolder;
use tallyline_shared_kernel::api::model::CaptureId;

use super::Stamp;
use super::import::{FolderAdmission, recorded_name};
use crate::file_metadata;
use crate::folder_scanner::{FolderScanIssue, configured_root};

const VERIFY_CHUNK_BYTES: usize = 64 * 1024;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// Retains the resolved parents and screenshot until the next open or drop.
#[derive(Default)]
pub struct WindowsFolderSource {
    binding: Option<Binding>,
}

struct Binding {
    folder: WatchedFolder,
    relative: PathBuf,
    parents: Vec<File>,
    file: File,
}

impl WindowsFolderSource {
    /// Opens a selected screenshot without following links below the resolved root.
    ///
    /// # Errors
    /// Rejects unverified names, inaccessible parents, redirection and non-regular files.
    pub fn bind(
        &mut self,
        folder: &WatchedFolder,
        relative: &Path,
    ) -> Result<File, FolderScanIssue> {
        self.binding = None;
        let original = Path::new(folder.location().as_os_str()).join(relative);
        if recorded_name(folder, &original).map(Path::as_os_str) != Some(relative.as_os_str()) {
            return Err(FolderScanIssue::ChangedLocation);
        }
        let root = configured_root(folder.location())?;
        let path = root.join(relative);
        let parents = pin_parents(&path)?;
        let file = open_file(&path, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
        configured_root(folder.location())?;
        let handle = file.try_clone()?;
        self.binding = Some(Binding {
            folder: folder.clone(),
            relative: relative.to_owned(),
            parents,
            file,
        });
        Ok(handle)
    }

    /// Excludes writers and rechecks the admitted bytes while holding the original handles.
    #[must_use]
    pub fn verify(&mut self, admission: &FolderAdmission<'_>) -> bool {
        self.binding
            .as_mut()
            .is_some_and(|binding| binding.verify(admission).is_ok())
    }
}

impl Binding {
    fn verify(&mut self, admission: &FolderAdmission<'_>) -> Result<(), FolderScanIssue> {
        if &self.folder != admission.folder()
            || self.relative.as_os_str() != admission.relative().as_os_str()
        {
            return Err(FolderScanIssue::ChangedLocation);
        }
        let root = configured_root(self.folder.location())?;
        let mut locked = open_file(&root.join(&self.relative), FILE_SHARE_READ)?;
        verify_bytes(&mut locked, admission)?;
        for parent in &self.parents {
            check_directory(parent)?;
        }
        configured_root(self.folder.location())?;
        self.file = locked;
        Ok(())
    }
}

fn pin_parents(path: &Path) -> Result<Vec<File>, FolderScanIssue> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(FolderScanIssue::RelativeRoot);
    };
    if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        || parts.next() != Some(Component::RootDir)
    {
        return Err(FolderScanIssue::ChangedLocation);
    }
    let mut current = PathBuf::from(prefix.as_os_str());
    current.push(std::path::MAIN_SEPARATOR_STR);
    let mut parents = Vec::new();
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(FolderScanIssue::ChangedLocation);
        };
        if name.as_encoded_bytes().contains(&b':') {
            return Err(FolderScanIssue::ChangedLocation);
        }
        let directory = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&current)?;
        check_directory(&directory)?;
        parents.push(directory);
        current.push(name);
    }
    Ok(parents)
}

fn check_directory(directory: &File) -> Result<(), FolderScanIssue> {
    let metadata = directory.metadata()?;
    if file_metadata::linked(&metadata) {
        return Err(FolderScanIssue::LinkSkipped);
    }
    if !metadata.is_dir() {
        return Err(FolderScanIssue::ChangedLocation);
    }
    Ok(())
}

fn open_file(path: &Path, sharing: u32) -> Result<File, FolderScanIssue> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(sharing)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if !file_metadata::regular_file(&file.metadata()?) {
        return Err(FolderScanIssue::ChangedLocation);
    }
    Ok(file)
}

fn verify_bytes(file: &mut File, admission: &FolderAdmission<'_>) -> Result<(), FolderScanIssue> {
    let expected = admission.file();
    let stamp = Some(Stamp {
        size: expected.size,
        modified: expected.modified,
    });
    if Stamp::read(file)? != stamp {
        return Err(FolderScanIssue::ChangedLocation);
    }
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; VERIFY_CHUNK_BYTES];
    let mut reader = (&mut *file).take(expected.size);
    while reader.limit() != 0 {
        if !admission.active() {
            return Err(FolderScanIssue::Cancelled);
        }
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Err(FolderScanIssue::ChangedLocation);
        }
        digest.update(
            buffer
                .get(..count)
                .ok_or(FolderScanIssue::ChangedLocation)?,
        );
    }
    if CaptureId::from_sha256(digest.finalize().into()) != expected.id
        || Stamp::read(file)? != stamp
    {
        return Err(FolderScanIssue::ChangedLocation);
    }
    Ok(())
}
