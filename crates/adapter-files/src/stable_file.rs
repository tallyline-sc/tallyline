// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Intake scheduling for an authorised open file.

pub(crate) mod batch;
pub(crate) mod folder;
pub(crate) mod import;
pub(crate) mod model;
pub(crate) mod register;
pub(crate) mod schedule;
#[cfg(windows)]
pub(crate) mod windows;

use std::fs::File;
use std::io::{self, Read, Seek};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};
use tallyline_shared_kernel::api::model::CaptureId;

use crate::image_intake::model::SetAsideReason;
use crate::image_intake::{self, IntakeError};
use folder::{FolderIntake, TimeRefusal};
use model::{FileFingerprint, FileIntake, FileRefusal, StableFileSettings};
use register::{Attempt, FileRegister, FileReservation, FileStatus};
use schedule::{Budget, DEADLINE, Stop};

const INITIAL_BACKOFF: Duration = Duration::from_millis(100);
const MAX_BACKOFF: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
}

impl Stamp {
    fn read(file: &File) -> io::Result<Option<Self>> {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Ok(None);
        }
        Ok(Some(Self {
            size: metadata.len(),
            modified: metadata.modified()?,
        }))
    }
}

enum Pending {
    Stability,
    Reservation,
    Refusal(FileRefusal),
}

impl Pending {
    fn expired<R: FileRegister>(
        self,
        handle: &File,
        register: &mut R,
    ) -> Result<FileIntake, R::Error> {
        match self {
            Self::Stability => Ok(FileIntake::Unstable),
            Self::Reservation => Ok(FileIntake::TimedOut),
            Self::Refusal(reason) => {
                if let Some(file) = reason.fingerprint {
                    let expected = Stamp {
                        size: file.size,
                        modified: file.modified,
                    };
                    match Stamp::read(handle) {
                        Ok(Some(current)) if current != expected => {
                            return Ok(FileIntake::Unstable);
                        }
                        Ok(None) => return Ok(FileIntake::NotRegular),
                        Err(error) => return Ok(FileIntake::SetAside(unreadable(error).into())),
                        Ok(Some(_)) => {}
                    }
                }
                Attempt::new(register).refuse(reason, || FileIntake::TimedOut)
            }
        }
    }
}

enum ObservationError {
    NotRegular,
    Unreadable(io::Error),
    Stopped(Stop),
}

enum AdmissionError<E> {
    Registration(E),
    Occupied(FileFingerprint, FileStatus),
    Stopped(Stop),
    Rejected(FileRefusal),
}

/// Observes one file on the intake worker without sleeping or reopening a path.
pub struct StableFileGate {
    file: File,
    settings: StableFileSettings,
    folder: Option<Box<FolderIntake>>,
    observed: Option<Stamp>,
    retry_at: Duration,
    budget: Budget,
    backoff: Duration,
    pending: Pending,
}

impl StableFileGate {
    /// Takes a read handle already bound to the authorised folder by the caller.
    #[must_use]
    pub fn new(file: File, settings: StableFileSettings) -> Self {
        Self {
            file,
            settings,
            folder: None,
            observed: None,
            retry_at: Duration::ZERO,
            budget: Budget::default(),
            backoff: INITIAL_BACKOFF,
            pending: Pending::Stability,
        }
    }

    /// Takes an authorised handle with its folder policy and filename evidence.
    #[must_use]
    pub fn for_folder(file: File, settings: StableFileSettings, folder: FolderIntake) -> Self {
        Self {
            folder: Some(Box::new(folder)),
            ..Self::new(file, settings)
        }
    }

    /// Polls with elapsed time since first sighting and acknowledges registration before pixels.
    /// Commit checked files with their capture. The gate records identified terminal refusals.
    /// The gate releases its own reservation on an inconclusive poll.
    ///
    /// # Errors
    /// Propagates register errors, including failure to release a reservation.
    pub fn poll<E>(
        self,
        clock: impl Fn() -> Duration,
        register: &mut impl FileRegister<Error = E>,
    ) -> Result<FileIntake, E> {
        self.poll_until(|| Ok(clock()), register)
    }

    fn poll_until<E>(
        mut self,
        clock: impl Fn() -> Result<Duration, Stop>,
        register: &mut impl FileRegister<Error = E>,
    ) -> Result<FileIntake, E> {
        let elapsed = match self.budget.sample(&clock) {
            Ok(elapsed) => elapsed,
            Err(Stop::Expired) => return self.pending.expired(&self.file, register),
            Err(stop) => return Ok(stop.into()),
        };
        if self.observed.is_none() && elapsed < self.retry_at {
            return Ok(self.wait());
        }
        let stamp = match self.observe(&clock) {
            Ok(stamp) => stamp,
            Err(error) => return Ok(self.observation_failed(error)),
        };
        if elapsed < self.retry_at {
            return Ok(self.wait());
        }
        let time = match self
            .folder
            .as_deref()
            .map(|folder| folder.select(stamp.modified))
            .transpose()
        {
            Ok(time) => time,
            Err(TimeRefusal::OutsideCutoff(time)) => return Ok(FileIntake::OutsideCutoff(time)),
            Err(TimeRefusal::Invalid) => return Ok(FileIntake::InvalidTime),
        };
        let mut attempt = Attempt::new(register);
        let result = self.check(stamp, &clock, &mut attempt);
        if !matches!(
            result,
            Err(AdmissionError::Registration(_) | AdmissionError::Stopped(_))
        ) {
            match self.observe(&clock) {
                Ok(current) if current != stamp => return attempt.release(self.wait()),
                Err(error) => return attempt.release(self.observation_failed(error)),
                Ok(_) => {}
            }
        }
        match result {
            Err(AdmissionError::Registration(error)) => Err(error),
            Err(AdmissionError::Stopped(stop)) => attempt.release(stop.into()),
            Ok(file) => Ok(FileIntake::Checked {
                file,
                time,
                checked_at: self.budget.elapsed(),
            }),
            Err(AdmissionError::Occupied(_, FileStatus::Decoding)) => {
                Ok(self.retry(Pending::Reservation))
            }
            Err(AdmissionError::Occupied(file, status)) => Ok(FileIntake::Skipped { file, status }),
            Err(AdmissionError::Rejected(refusal)) if refusal.reason.retryable() => {
                attempt.release(self.retry(Pending::Refusal(refusal)))
            }
            Err(AdmissionError::Rejected(refusal)) => {
                attempt.refuse(refusal, || self.retry(Pending::Reservation))
            }
        }
    }

    fn observation_failed(self, error: ObservationError) -> FileIntake {
        match error {
            ObservationError::NotRegular => FileIntake::NotRegular,
            ObservationError::Unreadable(error) => {
                self.retry(Pending::Refusal(unreadable(error).into()))
            }
            ObservationError::Stopped(stop) => stop.into(),
        }
    }

    fn observe(
        &mut self,
        clock: &impl Fn() -> Result<Duration, Stop>,
    ) -> Result<Stamp, ObservationError> {
        let measurement = Stamp::read(&self.file);
        let elapsed = self
            .budget
            .sample(clock)
            .map_err(ObservationError::Stopped)?;
        let stamp = match measurement {
            Ok(Some(stamp)) => stamp,
            Ok(None) => return Err(ObservationError::NotRegular),
            Err(error) => {
                self.observed = None;
                return Err(ObservationError::Unreadable(error));
            }
        };
        if self.observed != Some(stamp) {
            self.observed = Some(stamp);
            self.retry_at = elapsed.saturating_add(self.settings.quiet);
            self.backoff = INITIAL_BACKOFF;
            self.pending = Pending::Stability;
        }
        Ok(stamp)
    }

    fn check<E>(
        &mut self,
        stamp: Stamp,
        clock: &impl Fn() -> Result<Duration, Stop>,
        register: &mut Attempt<'_, impl FileRegister<Error = E>>,
    ) -> Result<FileFingerprint, AdmissionError<E>> {
        let bytes = self
            .read_bounded(stamp)
            .map_err(|reason| AdmissionError::Rejected(reason.into()))?;
        let fingerprint = FileFingerprint {
            id: CaptureId::from_sha256(Sha256::digest(&bytes).into()),
            size: stamp.size,
            modified: stamp.modified,
        };
        self.budget.sample(clock).map_err(AdmissionError::Stopped)?;
        let known = register
            .lookup(fingerprint.id)
            .map_err(AdmissionError::Registration)?;
        self.budget.sample(clock).map_err(AdmissionError::Stopped)?;
        if let Some(status) = known {
            return Err(AdmissionError::Occupied(fingerprint, status));
        }
        let refuse = |reason| {
            AdmissionError::Rejected(FileRefusal {
                reason,
                fingerprint: Some(fingerprint),
            })
        };
        if image_intake::incomplete_signature(&bytes) {
            return Err(refuse(SetAsideReason::DecodeFailed(
                "incomplete signature".into(),
            )));
        }
        match image_intake::decode(&bytes, &self.settings.limits, || {
            self.budget.sample(clock).map_err(AdmissionError::Stopped)?;
            let reservation = register
                .reserve(fingerprint)
                .map_err(AdmissionError::Registration)?;
            if let FileReservation::Occupied(status) = reservation {
                return Err(AdmissionError::Occupied(fingerprint, status));
            }
            self.budget.sample(clock).map_err(AdmissionError::Stopped)?;
            Ok(())
        }) {
            Ok(_) => Ok(fingerprint),
            Err(IntakeError::Rejected(reason)) => Err(refuse(reason)),
            Err(IntakeError::Registration(error)) => Err(error),
        }
    }

    fn wait(self) -> FileIntake {
        FileIntake::Waiting {
            retry_at: self.retry_at.min(DEADLINE),
            gate: self,
        }
    }

    fn retry(mut self, pending: Pending) -> FileIntake {
        self.pending = pending;
        self.retry_at = self.budget.elapsed().saturating_add(self.backoff);
        self.backoff = self.backoff.saturating_mul(2).min(MAX_BACKOFF);
        self.wait()
    }

    fn read_bounded(&mut self, stamp: Stamp) -> Result<Vec<u8>, SetAsideReason> {
        if stamp.size > self.settings.limits.max_file_bytes {
            return Err(SetAsideReason::FileTooLarge);
        }
        let size = usize::try_from(stamp.size).map_err(|_| SetAsideReason::FileTooLarge)?;
        let mut bytes = vec![0; size];
        self.file.rewind().map_err(unreadable)?;
        self.file.read_exact(&mut bytes).map_err(unreadable)?;
        if Stamp::read(&self.file).map_err(unreadable)? != Some(stamp) {
            return Err(SetAsideReason::FileUnreadable(
                "file changed while reading".into(),
            ));
        }
        Ok(bytes)
    }
}

impl From<Stop> for FileIntake {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Cancelled => Self::Cancelled,
            Stop::Regressed => Self::ClockRegressed,
            Stop::Expired => Self::TimedOut,
        }
    }
}

fn unreadable(error: io::Error) -> SetAsideReason {
    SetAsideReason::FileUnreadable(error.kind().to_string())
}
