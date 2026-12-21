// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Worker-local test register and monotonic scheduler for synthetic files.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tallyline_adapter_files::api::model::{
    CommitDecision, FileFingerprint, FileReservation, FileStatus, FolderAdmission, FolderScanIssue,
    SetAsideReason,
};
use tallyline_adapter_files::api::{FileRegister, FolderRegister, ImportControl};
use tallyline_capture::api::model::{CaptureOrigin, WatchedFolder};
use tallyline_shared_kernel::api::model::CaptureId;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Interruption {
    #[default]
    None,
    Declined,
    CommitError,
    LostAcknowledgement,
    LookupError,
    RecordError,
    ReleaseError,
    ConcurrentReservation,
    ConcurrentRefusal,
}

#[derive(Default)]
pub(super) struct Register<'a> {
    pub(super) on_lookup: Option<&'a Cell<bool>>,
    pub(super) on_reserve: Option<&'a dyn Fn() -> io::Result<()>>,
    pub(super) interruption: Interruption,
    pub(super) releases: usize,
    pub(super) committed: BTreeMap<CaptureId, CaptureOrigin>,
    pub(super) opens: usize,
    pub(super) opened: Option<PathBuf>,
    pub(super) entries: BTreeMap<CaptureId, FileStatus>,
    pub(super) held: Option<CaptureId>,
    pub(super) last: Option<CaptureId>,
    pub(super) reservations: usize,
}

impl Register<'_> {
    pub(super) fn unavailable() -> Self {
        Self {
            interruption: Interruption::LookupError,
            ..Self::default()
        }
    }

    pub(super) fn accept(&mut self, file: FileFingerprint) {
        assert_eq!(self.held.take(), Some(file.id));
        assert_eq!(
            self.entries.insert(file.id, FileStatus::Imported),
            Some(FileStatus::Decoding)
        );
    }
}

impl FolderRegister for Register<'_> {
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue> {
        self.opens += 1;
        self.opened = Some(relative.to_path_buf());
        Ok(File::open(
            Path::new(folder.location().resolved()).join(relative),
        )?)
    }

    fn delivered(&mut self, id: CaptureId) -> io::Result<()> {
        assert!(self.committed.contains_key(&id));
        Ok(())
    }

    fn commit(&mut self, admission: FolderAdmission<'_>) -> io::Result<CommitDecision> {
        assert_eq!(admission.file().id, admission.image().origin().id);
        assert!(admission.folder().enabled());
        assert_eq!(self.opened.as_deref(), Some(admission.relative()));
        if self.interruption == Interruption::Declined {
            return Ok(CommitDecision::Declined);
        }
        if self.interruption == Interruption::CommitError {
            return Err(io::Error::other("commit interrupted"));
        }
        assert!(
            self.committed
                .insert(admission.file().id, admission.image().origin())
                .is_none()
        );
        self.accept(admission.file());
        if self.interruption == Interruption::LostAcknowledgement {
            return Err(io::Error::other("acknowledgement lost"));
        }
        Ok(CommitDecision::Committed)
    }
}

impl FileRegister for Register<'_> {
    type Error = io::Error;

    fn lookup(&mut self, id: CaptureId) -> io::Result<Option<FileStatus>> {
        if let Some(cancelled) = self.on_lookup {
            cancelled.set(true);
        }
        if self.interruption == Interruption::LookupError {
            return Err(io::Error::other("lookup failed"));
        }
        Ok(self.entries.get(&id).copied())
    }

    fn reserve(&mut self, file: FileFingerprint) -> io::Result<FileReservation> {
        if let Some(action) = self.on_reserve {
            action()?;
        }
        self.last = Some(file.id);
        self.reservations += 1;
        if self.interruption == Interruption::ConcurrentReservation {
            self.entries.insert(file.id, FileStatus::Decoding);
        }
        if let Some(status) = self.lookup(file.id)? {
            return Ok(FileReservation::Occupied(status));
        }
        self.entries.insert(file.id, FileStatus::Decoding);
        self.held = Some(file.id);
        Ok(FileReservation::Acquired)
    }

    fn fail_reserved(&mut self, file: FileFingerprint, _: &SetAsideReason) -> io::Result<()> {
        assert_eq!(self.held.take(), Some(file.id));
        assert_eq!(
            self.entries.insert(file.id, FileStatus::Failed),
            Some(FileStatus::Decoding)
        );
        Ok(())
    }

    fn record_if_vacant(
        &mut self,
        file: FileFingerprint,
        _: &SetAsideReason,
    ) -> io::Result<Option<FileStatus>> {
        if self.interruption == Interruption::RecordError {
            return Err(io::Error::other("failure record unavailable"));
        }
        if self.interruption == Interruption::ConcurrentRefusal {
            self.entries.insert(file.id, FileStatus::Decoding);
        }
        if let Some(status) = self.lookup(file.id)? {
            return Ok(Some(status));
        }
        self.entries.insert(file.id, FileStatus::Failed);
        Ok(None)
    }

    fn release(&mut self, file: FileFingerprint) -> io::Result<()> {
        self.releases += 1;
        if self.interruption == Interruption::ReleaseError {
            return Err(io::Error::other("release failed"));
        }
        assert_eq!(self.held.take(), Some(file.id));
        assert_eq!(self.entries.remove(&file.id), Some(FileStatus::Decoding));
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Schedule<'a> {
    stop: Option<&'a Cell<bool>>,
    pub(super) elapsed: Cell<Duration>,
    pub(super) cancelled: Cell<bool>,
}

impl<'a> Schedule<'a> {
    pub(super) fn cancellable(stop: &'a Cell<bool>) -> Self {
        Self {
            stop: Some(stop),
            ..Self::default()
        }
    }
}

impl ImportControl for Schedule<'_> {
    fn elapsed(&self) -> Duration {
        self.elapsed.get()
    }

    fn wait_until(&self, deadline: Duration) {
        assert!(deadline > self.elapsed());
        self.elapsed.set(deadline);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.get() || self.stop.is_some_and(Cell::get)
    }
}
