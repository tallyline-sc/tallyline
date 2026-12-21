// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admit one local panel inspection against the queue and report owners.

use super::{FileObservation, ProcessedFile, choice};
use crate::api::{SqliteReferenceCache, StorageError};
use crate::ocr_read;
use tallyline_capture::api::model::FrozenAssignment;
use tallyline_shared_kernel::api::model::CaptureId;

/// Original metadata admitted for one inspection on the serial report worker.
pub struct ReviewSource(ProcessedFile);

impl ReviewSource {
    /// Returns the registered source and the expected content digest.
    #[must_use]
    pub fn observation(&self) -> FileObservation<'_> {
        self.0.observation()
    }
}

impl SqliteReferenceCache {
    /// Admits only a bound queue capture without an active report in the same snapshot.
    ///
    /// # Errors
    /// Refuses invalid assignments, damaged ownership data and database failures.
    pub fn review_source(&mut self, id: CaptureId) -> Result<Option<ReviewSource>, StorageError> {
        let tx = self.connection.transaction()?;
        ocr_read::check_ownership_view(&tx)?;
        let Some(image) = choice::queued(&tx, id)? else {
            return Ok(None);
        };
        if !matches!(image.assignment(), FrozenAssignment::Bound { .. })
            || ocr_read::claimed(&tx, id)?
        {
            return Ok(None);
        }
        let file = ProcessedFile::find(&tx, id)?.ok_or(StorageError::InvalidCache)?;
        tx.commit()?;
        Ok(Some(ReviewSource(file)))
    }
}
