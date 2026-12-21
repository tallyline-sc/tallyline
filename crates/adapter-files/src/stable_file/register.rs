// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Content-based admission of a stable image.

use tallyline_shared_kernel::api::model::CaptureId;

use super::{FileFingerprint, FileIntake, FileRefusal, SetAsideReason};

/// A register decision that excludes a file from decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    /// An intake worker owns the current decode attempt.
    Decoding,
    /// The content has been imported.
    Imported,
    /// An unsuccessful or interrupted import requires explicit re-import.
    Failed,
    /// A selected source or its registration changed before the retry.
    Changed,
}

/// Result of trying to register a decode attempt by content hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileReservation {
    /// The caller owns a committed decoding entry for this attempt.
    Acquired,
    /// Another attempt already registered the same bytes.
    Occupied(FileStatus),
}

/// A single intake worker's access to the processed-file register.
pub trait FileRegister {
    /// Failure to read or commit the registration.
    type Error;

    /// Checks the content identity before parsing the image header.
    ///
    /// # Errors
    /// Returns an error if the status cannot be established.
    fn lookup(&mut self, id: CaptureId) -> Result<Option<FileStatus>, Self::Error>;

    /// Atomically checks the hash again and commits the decoding entry if vacant.
    ///
    /// # Errors
    /// Returns an error if the reservation cannot be confirmed.
    fn reserve(&mut self, file: FileFingerprint) -> Result<FileReservation, Self::Error>;

    /// Atomically records a failure only for an unclaimed hash.
    /// Returns the existing status if another entry prevented the write.
    ///
    /// # Errors
    /// Returns an error if the outcome cannot be confirmed.
    fn record_if_vacant(
        &mut self,
        file: FileFingerprint,
        reason: &SetAsideReason,
    ) -> Result<Option<FileStatus>, Self::Error>;

    /// Atomically marks the reservation acquired in this poll as failed.
    ///
    /// # Errors
    /// Refuses a missing or superseded reservation.
    fn fail_reserved(
        &mut self,
        file: FileFingerprint,
        reason: &SetAsideReason,
    ) -> Result<(), Self::Error>;

    /// Releases only this worker's still-owned reservation for an inconclusive poll.
    ///
    /// # Errors
    /// Returns an error if ownership or release cannot be confirmed.
    fn release(&mut self, file: FileFingerprint) -> Result<(), Self::Error>;
}

pub(super) struct Attempt<'a, R> {
    register: &'a mut R,
    acquired: Option<FileFingerprint>,
}

impl<'a, R: FileRegister> Attempt<'a, R> {
    pub(super) fn new(register: &'a mut R) -> Self {
        Self {
            register,
            acquired: None,
        }
    }

    pub(super) fn lookup(&mut self, id: CaptureId) -> Result<Option<FileStatus>, R::Error> {
        self.register.lookup(id)
    }

    pub(super) fn reserve(&mut self, file: FileFingerprint) -> Result<FileReservation, R::Error> {
        let reservation = self.register.reserve(file)?;
        if reservation == FileReservation::Acquired {
            self.acquired = Some(file);
        }
        Ok(reservation)
    }

    pub(super) fn refuse(
        self,
        refusal: FileRefusal,
        busy: impl FnOnce() -> FileIntake,
    ) -> Result<FileIntake, R::Error> {
        let Some(file) = refusal.fingerprint else {
            return self.release(FileIntake::SetAside(refusal));
        };
        if let Some(reserved) = self.acquired {
            self.register.fail_reserved(reserved, &refusal.reason)?;
            return Ok(FileIntake::SetAside(refusal));
        }
        match self.register.record_if_vacant(file, &refusal.reason)? {
            Some(FileStatus::Decoding) => Ok(busy()),
            Some(status) => Ok(FileIntake::Skipped { file, status }),
            None => Ok(FileIntake::SetAside(refusal)),
        }
    }

    pub(super) fn release(self, intake: FileIntake) -> Result<FileIntake, R::Error> {
        if let Some(file) = self.acquired {
            self.register.release(file)?;
        }
        Ok(intake)
    }
}
