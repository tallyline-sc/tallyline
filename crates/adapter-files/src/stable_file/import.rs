// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finish a single folder import on the bounded intake worker.

use std::fs::File;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSettings, FileArrival, FolderDepth, FolderEvidence,
    ImportMode, ImportedCapture, WatchedFolder,
};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};

use tallyline_shared_kernel::api::model::CaptureId;

use super::folder::FolderIntake;
use super::register::{FileRegister, FileStatus};
use super::schedule::{self, Budget, ImportControl, Stop};
use super::{FileFingerprint, FileIntake, FileRefusal, StableFileGate, StableFileSettings};
use crate::folder_scanner::FolderScanIssue;
use crate::screenshot_folder;

/// A checked source and the capture to store with its reservation.
pub struct FolderAdmission<'a> {
    folder: &'a WatchedFolder,
    relative: &'a Path,
    file: FileFingerprint,
    image: ImportedCapture,
    checkpoint: &'a dyn Fn() -> Result<(), Stop>,
}

impl<'a> FolderAdmission<'a> {
    /// Checks the candidate deadline and cancellation during source verification.
    #[must_use]
    pub fn active(&self) -> bool {
        (self.checkpoint)().is_ok()
    }

    /// Returns the configured source that supplied the admission policy.
    #[must_use]
    pub const fn folder(&self) -> &'a WatchedFolder {
        self.folder
    }

    /// Returns the authorised file name relative to the configured root.
    #[must_use]
    pub const fn relative(&self) -> &'a Path {
        self.relative
    }

    /// Returns the identity from the check decode.
    #[must_use]
    pub const fn file(&self) -> FileFingerprint {
        self.file
    }

    /// Returns the capture with its frozen environment decision.
    #[must_use]
    pub const fn image(&self) -> ImportedCapture {
        self.image
    }
}

/// Confirmed outcome of the register transaction for one checked image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitDecision {
    /// The image, event and imported mark were committed together.
    Committed,
    /// No changes were committed and the caller still owns its reservation.
    Declined,
}

/// One worker's authorised file access and register transactions for a folder import.
pub trait FolderRegister: FileRegister {
    /// Binds the candidate and this attempt to a regular file beneath the configured root.
    /// The binding applies to all subsequent register operations until the attempt ends.
    ///
    /// # Errors
    /// Refuses links, redirection, replacement and any failure to verify the opened handle.
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue>;

    /// Releases the candidate before delivery, including on an aborted attempt.
    fn close_source(&mut self) {}

    /// Confirms handoff of the committed image after the queue accepts it.
    ///
    /// # Errors
    /// Propagates an unconfirmed notification write.
    fn delivered(&mut self, id: CaptureId) -> Result<(), Self::Error>;

    /// Checks ownership and source validity and atomically saves the capture, event and imported mark.
    ///
    /// # Errors
    /// An error requires reconciliation and never permits a blind release or another decode.
    fn commit(&mut self, admission: FolderAdmission<'_>) -> Result<CommitDecision, Self::Error>;
}

/// Final result for one authorised file, with no pixels or path.
pub enum FolderOutcome {
    /// The register confirmed the capture transaction.
    Imported(ImportedCapture),
    /// The content was already imported or requires explicit re-import.
    Skipped(FileStatus),
    /// The capture was at or before the configured cutoff.
    OutsideCutoff(CaptureTime),
    /// The folder or file was ineligible for this import.
    Excluded,
    /// The import was cancelled before committing.
    Cancelled,
    /// The register declined and released this attempt.
    Declined,
    /// The attributed time could not be represented.
    InvalidTime,
    /// Source authorisation or discovery failed for this entry.
    Unavailable(FolderScanIssue),
    /// The open handle was not a regular file.
    NotRegular,
    /// The worker's monotonic clock moved backwards.
    ClockRegressed,
    /// The time budget expired during admission.
    TimedOut,
    /// The source never became stable.
    Unstable,
    /// The image was set aside with its reason.
    SetAside(FileRefusal),
}

fn includes(folder: &WatchedFolder, relative: &Path, arrival: FileArrival) -> bool {
    let selection = folder.selection();
    folder.enabled()
        && !matches!(
            (folder.mode(), arrival),
            (ImportMode::Manual, FileArrival::Watched { .. })
        )
        && relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && (selection.depth() == FolderDepth::Recursive || relative.components().count() == 1)
        && relative
            .extension()
            .is_some_and(|ext| selection.includes(ext))
}

/// Resolves only an exact recorded spelling within the current manual selection.
#[must_use]
pub fn recorded_name<'a>(folder: &WatchedFolder, original: &'a Path) -> Option<&'a Path> {
    let root = Path::new(folder.location().as_os_str());
    let relative = original.strip_prefix(root).ok()?;
    if !includes(folder, relative, FileArrival::Imported) || relative.file_name().is_none() {
        return None;
    }
    let rebuilt: PathBuf = relative.components().collect();
    (root.join(rebuilt).as_os_str() == original.as_os_str()).then_some(relative)
}

/// Immutable intake rules for a confirmed folder and its environment mapping.
pub struct FolderImport<'a, Z> {
    pub(super) folder: &'a WatchedFolder,
    mapping: &'a EnvironmentMapping,
    zone: &'a Z,
    settings: StableFileSettings,
    timing: CaptureTimeSettings,
}

impl<'a, Z: LocalTimeZone> FolderImport<'a, Z> {
    /// Uses the default time, stability and decoding limits.
    #[must_use]
    pub fn new(folder: &'a WatchedFolder, mapping: &'a EnvironmentMapping, zone: &'a Z) -> Self {
        Self {
            folder,
            mapping,
            zone,
            settings: StableFileSettings::default(),
            timing: CaptureTimeSettings::default(),
        }
    }

    /// Applies the configured stability, decoding and capture time policies.
    #[must_use]
    pub fn with_settings(self, settings: StableFileSettings, timing: CaptureTimeSettings) -> Self {
        Self {
            settings,
            timing,
            ..self
        }
    }

    /// Opens an eligible relative name and completes its import on the intake worker.
    /// Only a confirmed commit yields an image for the queue.
    ///
    /// # Errors
    /// Propagates register errors, including unconfirmed commits and releases.
    pub fn run<R: FolderRegister>(
        &self,
        relative: &Path,
        arrival: FileArrival,
        control: &impl ImportControl,
        observed: impl FnOnce(CaptureTime) -> Option<GameEnvironment>,
        register: &mut R,
    ) -> Result<FolderOutcome, R::Error> {
        if !includes(self.folder, relative, arrival) {
            return Ok(FolderOutcome::Excluded);
        }
        let sample = || {
            let elapsed = control.elapsed();
            if control.cancelled() {
                Err(Stop::Cancelled)
            } else {
                Ok(elapsed)
            }
        };
        let gate = match self.open(relative, arrival, sample, register) {
            Ok(gate) => gate,
            Err(outcome) => return Ok(outcome),
        };
        let result = self.process(relative, control, observed, register, gate, sample);
        register.close_source();
        result
    }

    fn process<R: FolderRegister>(
        &self,
        relative: &Path,
        control: &impl ImportControl,
        observed: impl FnOnce(CaptureTime) -> Option<GameEnvironment>,
        register: &mut R,
        mut gate: StableFileGate,
        sample: impl Fn() -> Result<Duration, Stop>,
    ) -> Result<FolderOutcome, R::Error> {
        loop {
            match gate.poll_until(&sample, register)? {
                FileIntake::Waiting {
                    gate: pending,
                    retry_at,
                } => {
                    control.wait_until(retry_at);
                    gate = pending;
                }
                FileIntake::Checked {
                    file,
                    time: Some(time),
                    checked_at,
                } => {
                    if control.cancelled() {
                        register.release(file)?;
                        return Ok(FolderOutcome::Cancelled);
                    }
                    let image = self.capture(CaptureOrigin { id: file.id, time }, observed(time));
                    let admission = FolderAdmission {
                        folder: self.folder,
                        relative,
                        file,
                        image,
                        checkpoint: &|| schedule::check(checked_at, sample()?),
                    };
                    return admission.finish(register);
                }
                FileIntake::Checked {
                    file, time: None, ..
                } => {
                    register.release(file)?;
                    return Ok(FolderOutcome::InvalidTime);
                }
                FileIntake::Cancelled => return Ok(FolderOutcome::Cancelled),
                FileIntake::OutsideCutoff(time) => return Ok(FolderOutcome::OutsideCutoff(time)),
                FileIntake::InvalidTime => return Ok(FolderOutcome::InvalidTime),
                FileIntake::Skipped {
                    status: FileStatus::Changed,
                    ..
                } => {
                    return Ok(FolderOutcome::Unavailable(FolderScanIssue::ChangedLocation));
                }
                FileIntake::Skipped { status, .. } => return Ok(FolderOutcome::Skipped(status)),
                FileIntake::NotRegular => return Ok(FolderOutcome::NotRegular),
                FileIntake::ClockRegressed => return Ok(FolderOutcome::ClockRegressed),
                FileIntake::TimedOut => return Ok(FolderOutcome::TimedOut),
                FileIntake::Unstable => return Ok(FolderOutcome::Unstable),
                FileIntake::SetAside(reason) => return Ok(FolderOutcome::SetAside(reason)),
            }
        }
    }

    fn open(
        &self,
        relative: &Path,
        arrival: FileArrival,
        sample: impl Fn() -> Result<Duration, Stop>,
        register: &mut impl FolderRegister,
    ) -> Result<StableFileGate, FolderOutcome> {
        let mut budget = Budget::default();
        budget.sample(&sample).map_err(FolderOutcome::from)?;
        let file = match register.open(self.folder, relative) {
            Ok(file) => file,
            Err(FolderScanIssue::Cancelled) => return Err(FolderOutcome::Cancelled),
            Err(issue) => return Err(FolderOutcome::Unavailable(issue)),
        };
        let name = relative
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let policy = FolderIntake::new(name, arrival, self.folder.cutoff(), self.timing, self.zone);
        let mut gate = StableFileGate::for_folder(file, self.settings, policy);
        gate.budget = budget;
        Ok(gate)
    }

    fn capture(
        &self,
        image: CaptureOrigin,
        observed_at_capture: Option<GameEnvironment>,
    ) -> ImportedCapture {
        let selected = Path::new(self.folder.location().as_os_str());
        let evidence = FolderEvidence {
            choice: self.folder.environment(),
            from_path: screenshot_folder::screenshot_folder_channel(selected),
            observed_at_capture,
        };
        ImportedCapture::from_folder(image, evidence, self.mapping)
    }
}

impl FolderAdmission<'_> {
    fn finish<R: FolderRegister>(self, register: &mut R) -> Result<FolderOutcome, R::Error> {
        let file = self.file;
        let image = self.image;
        let checkpoint = self.checkpoint;
        let outcome = match checkpoint() {
            Err(stop) => stop.into(),
            Ok(()) => match register.commit(self)? {
                CommitDecision::Committed => return Ok(FolderOutcome::Imported(image)),
                CommitDecision::Declined => {
                    checkpoint().map_or_else(FolderOutcome::from, |()| FolderOutcome::Declined)
                }
            },
        };
        register.release(file)?;
        Ok(outcome)
    }
}

impl From<Stop> for FolderOutcome {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Cancelled => Self::Cancelled,
            Stop::Expired => Self::TimedOut,
            Stop::Regressed => Self::ClockRegressed,
        }
    }
}
