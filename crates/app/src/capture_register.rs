// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bind the stable file gate to one authorised name and the SQLite writer.

mod retention;

use std::fs::File;
use std::path::{Component, Path, PathBuf};
use tallyline_adapter_files::api::model::{
    CommitDecision, FileFingerprint, FileReservation, FileStatus, FolderAdmission, FolderScanIssue,
    SetAsideReason,
};
use tallyline_adapter_files::api::{FileRegister, FolderRegister};
use tallyline_adapter_storage::api::model::{
    DecodeClaim, DecodePermit, FileObservation, IntakeFailure, OriginalPresence, ProcessedFile,
    ProcessingState,
};
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_capture::api::model::{CaptureFolders, WatchedFolder};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::CaptureId;

/// Authorises a file and retains its binding until the attempt ends.
pub trait AuthorisedFolder {
    /// Opens a regular file beneath the configured root and binds it against replacement.
    ///
    /// # Errors
    /// Refuses links, reparse points, redirection or any unverified handle.
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue>;

    /// Releases any remaining file and directory handles.
    fn close(&mut self) {}

    /// Confirms absence only under a stable view of all scanned roots through the next write.
    /// A missing parent, changed scan or unverified lookup requires `Unknown`.
    fn original_presence(
        &mut self,
        _roots: &CaptureFolders,
        _folder: &WatchedFolder,
        _relative: &Path,
    ) -> OriginalPresence {
        OriginalPresence::Unknown
    }

    /// Checks the current folder, handle and bytes against the admission before committing.
    fn confirms(&mut self, admission: &FolderAdmission<'_>) -> bool;
}

#[cfg(windows)]
impl AuthorisedFolder for tallyline_adapter_files::api::WindowsFolderSource {
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue> {
        self.bind(folder, relative)
    }

    fn confirms(&mut self, admission: &FolderAdmission<'_>) -> bool {
        self.verify(admission)
    }

    fn close(&mut self) {
        *self = Self::default();
    }
}

/// Serial intake of authorised files on one SQLite connection.
pub struct CaptureFileRegister<C, F> {
    storage: SqliteReferenceCache,
    clock: C,
    source: F,
    original: Option<PathBuf>,
    held: Option<(FileFingerprint, DecodePermit)>,
    retry: Option<ProcessedFile>,
    aliases: Option<retention::Aliases>,
}

impl<C: Clock, F: AuthorisedFolder> CaptureFileRegister<C, F> {
    /// Uses an authorised source and a dedicated connection on the image worker.
    #[must_use]
    pub fn for_folder(storage: SqliteReferenceCache, clock: C, source: F) -> Self {
        Self {
            storage,
            clock,
            source,
            original: None,
            held: None,
            retry: None,
            aliases: None,
        }
    }

    pub(crate) fn retrying(self, selected: ProcessedFile) -> Self {
        Self {
            retry: Some(selected),
            ..self
        }
    }

    fn observation<'a>(
        clock: &C,
        path: Option<&'a Path>,
        file: FileFingerprint,
    ) -> Result<FileObservation<'a>, StorageError> {
        Ok(FileObservation {
            id: file.id,
            path: path.ok_or(StorageError::InvalidCache)?,
            size: file.size,
            modified: file.modified,
            observed: clock.now(),
        })
    }

    fn take(&mut self, file: FileFingerprint) -> Result<DecodePermit, StorageError> {
        self.held
            .take_if(|(fingerprint, _)| *fingerprint == file)
            .map(|(_, permit)| permit)
            .ok_or(StorageError::InvalidCache)
    }
}

impl<C: Clock, F: AuthorisedFolder> FolderRegister for CaptureFileRegister<C, F> {
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue> {
        if self.held.is_some()
            || relative.file_name().is_none()
            || !relative
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(FolderScanIssue::ChangedLocation);
        }
        self.original = None;
        let handle = self.source.open(folder, relative)?;
        self.original = Some(Path::new(folder.location().as_os_str()).join(relative));
        Ok(handle)
    }

    fn close_source(&mut self) {
        self.source.close();
        self.original = None;
    }

    fn delivered(&mut self, id: CaptureId) -> Result<(), StorageError> {
        self.storage.acknowledge_import(id)
    }

    fn commit(&mut self, admission: FolderAdmission<'_>) -> Result<CommitDecision, StorageError> {
        if !self.source.confirms(&admission) || !admission.active() {
            return Ok(CommitDecision::Declined);
        }
        let permit = self.take(admission.file())?;
        self.storage.commit_capture(permit, admission.image())?;
        Ok(CommitDecision::Committed)
    }
}

impl<C: Clock, F: AuthorisedFolder> FileRegister for CaptureFileRegister<C, F> {
    type Error = StorageError;

    fn lookup(&mut self, id: CaptureId) -> Result<Option<FileStatus>, Self::Error> {
        if self
            .retry
            .as_ref()
            .is_some_and(|selected| selected.observation().id != id)
        {
            return Ok(Some(FileStatus::Changed));
        }
        let current = self.storage.processed_file(id)?;
        if let Some(selected) = &self.retry {
            let Some(entry) = current else {
                return Ok(Some(FileStatus::Changed));
            };
            return Ok(match entry.state() {
                ProcessingState::Interrupted | ProcessingState::Failed(_)
                    if selected.state() == entry.state()
                        && selected.observation() == entry.observation() =>
                {
                    None
                }
                ProcessingState::Interrupted
                | ProcessingState::Failed(_)
                | ProcessingState::Decoding => Some(FileStatus::Changed),
                ProcessingState::Imported => Some(FileStatus::Imported),
            });
        }
        if let Some(entry) = &current
            && self.original.as_deref().map(Path::as_os_str)
                != Some(entry.observation().path.as_os_str())
        {
            self.protect(id);
        }
        Ok(current.map(|entry| status(entry.state())))
    }

    fn reserve(&mut self, file: FileFingerprint) -> Result<FileReservation, Self::Error> {
        if self.held.is_some() {
            return Err(StorageError::InvalidCache);
        }
        if let Some(selected) = &self.retry {
            if selected.observation().id != file.id {
                return Ok(FileReservation::Occupied(FileStatus::Changed));
            }
            let Some(permit) = self.storage.reserve_retry(selected)? else {
                return Ok(FileReservation::Occupied(FileStatus::Changed));
            };
            self.held = Some((file, permit));
            return Ok(FileReservation::Acquired);
        }
        match self.storage.reserve_decode(Self::observation(
            &self.clock,
            self.original.as_deref(),
            file,
        )?)? {
            DecodeClaim::Acquired(permit) => {
                self.held = Some((file, permit));
                Ok(FileReservation::Acquired)
            }
            DecodeClaim::Occupied(state) => {
                self.protect(file.id);
                Ok(FileReservation::Occupied(status(state)))
            }
        }
    }

    fn record_if_vacant(
        &mut self,
        file: FileFingerprint,
        reason: &SetAsideReason,
    ) -> Result<Option<FileStatus>, Self::Error> {
        if self.retry.is_some() {
            return match self.reserve(file)? {
                FileReservation::Occupied(status) => Ok(Some(status)),
                FileReservation::Acquired => {
                    self.fail_reserved(file, reason)?;
                    Ok(None)
                }
            };
        }
        let existing = self.storage.record_refusal(
            Self::observation(&self.clock, self.original.as_deref(), file)?,
            failure(reason),
        )?;
        if existing.is_some() {
            self.protect(file.id);
        }
        Ok(existing.map(status))
    }

    fn fail_reserved(
        &mut self,
        file: FileFingerprint,
        reason: &SetAsideReason,
    ) -> Result<(), Self::Error> {
        let permit = self.take(file)?;
        self.storage.fail_decode(permit, failure(reason))
    }

    fn release(&mut self, file: FileFingerprint) -> Result<(), Self::Error> {
        let permit = self.take(file)?;
        self.storage.release_decode(permit)
    }
}

fn status(state: ProcessingState) -> FileStatus {
    match state {
        ProcessingState::Decoding => FileStatus::Decoding,
        ProcessingState::Imported => FileStatus::Imported,
        ProcessingState::Failed(_) | ProcessingState::Interrupted => FileStatus::Failed,
    }
}

pub(crate) fn failure(reason: &SetAsideReason) -> IntakeFailure {
    match reason {
        SetAsideReason::FileUnreadable(_) => IntakeFailure::Unreadable,
        SetAsideReason::HeaderTooLarge => IntakeFailure::Header,
        SetAsideReason::MemoryLimit => IntakeFailure::Memory,
        SetAsideReason::HdrFormat(_) => IntakeFailure::Hdr,
        SetAsideReason::HdrOrUnsupportedEncoding(_) => IntakeFailure::Colour,
        SetAsideReason::UnsupportedFormat => IntakeFailure::Format,
        SetAsideReason::FileTooLarge => IntakeFailure::Size,
        SetAsideReason::TooManyPixels => IntakeFailure::Pixels,
        SetAsideReason::ProfileTooLarge => IntakeFailure::Profile,
        SetAsideReason::DecodeFailed(_) => IntakeFailure::Decode,
    }
}
