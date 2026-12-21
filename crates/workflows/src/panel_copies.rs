// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local source evidence for one capture in an OCR Draft.

use crate::draft_evidence::{DraftEvidence, DraftPage};
use tallyline_recognition::api::model::SourceGeometry;
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::{CaptureId, ImageRaster};

/// Failure to retain or reopen both masked panels together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelCopyFailure {
    /// The pair has no validated source-scale correction.
    UnverifiedScale,
    /// Storage cannot measure available space.
    SpaceUnknown {
        /// Bytes needed for the blocked file, or zero for the reserve alone.
        write_bytes: u64,
    },
    /// Writing the pair would breach the configured reserve.
    LowSpace {
        /// Bytes needed for the blocked file, or zero for the reserve alone.
        write_bytes: u64,
    },
    /// The expected pair is missing, invalid or belongs to another capture.
    MissingOrChanged,
    /// Private storage could not publish the pair.
    Unavailable,
}

/// Restored view pixels without any authority to submit or modify a Draft.
#[derive(Debug, PartialEq, Eq)]
pub struct PanelView {
    /// Rectified shop raster in the coordinate system of its field evidence.
    pub shop: ImageRaster,
    /// Rectified location raster from the same correction.
    pub location: ImageRaster,
}

/// Stores complete, redacted pairs separately from confirmed manual attachments.
pub trait PanelCopyStore {
    /// Writes a source-scale pair before publishing its digest in a Draft.
    ///
    /// # Errors
    /// Refuses unverified geometry, insufficient space or a failed private write.
    fn save_pair(&mut self, page: &DraftPage) -> Result<ImageHash, PanelCopyFailure>;

    /// Confirms that the complete pair still matches the staged digest.
    ///
    /// # Errors
    /// Refuses missing, unreadable or changed files.
    fn verify_pair(&self, digest: ImageHash) -> Result<(), PanelCopyFailure>;

    /// Opens both masked panels using the Draft's capture, copy digest and original correction.
    ///
    /// # Errors
    /// Rejects missing or changed evidence without consulting the original file.
    fn load_pair(
        &self,
        capture: CaptureId,
        digest: ImageHash,
        geometry: &SourceGeometry,
    ) -> Result<PanelView, PanelCopyFailure>;
}

/// A complete set of private copy digests bound to one immutable worksheet snapshot.
pub struct StagedEvidence<'a> {
    draft: &'a DraftEvidence,
    digests: Vec<ImageHash>,
}

impl DraftEvidence {
    /// Stages all masked pairs in scroll order before a Draft transaction.
    /// Retry with the same snapshot to verify and reuse copies from an interrupted attempt.
    ///
    /// # Errors
    /// Returns the first storage or scale failure without exposing a partial set.
    pub fn stage(
        &self,
        store: &mut impl PanelCopyStore,
    ) -> Result<StagedEvidence<'_>, PanelCopyFailure> {
        if self
            .pages()
            .iter()
            .any(|page| page.panels().source_geometry().is_none())
        {
            return Err(PanelCopyFailure::UnverifiedScale);
        }
        let digests = self
            .pages()
            .iter()
            .map(|page| store.save_pair(page))
            .collect::<Result<_, _>>()?;
        Ok(StagedEvidence {
            draft: self,
            digests,
        })
    }
}

impl StagedEvidence<'_> {
    /// Checks every staged file immediately before the database handover.
    ///
    /// # Errors
    /// Stops at the first unreadable or changed pair.
    pub fn verify(&self, store: &impl PanelCopyStore) -> Result<(), PanelCopyFailure> {
        self.digests
            .iter()
            .try_for_each(|&digest| store.verify_pair(digest))
    }

    /// Returns the exact snapshot whose pages were staged.
    #[must_use]
    pub const fn draft(&self) -> &DraftEvidence {
        self.draft
    }

    /// Pairs each original page with its verified copy digest in scroll order.
    pub fn pages(&self) -> impl ExactSizeIterator<Item = (&DraftPage, ImageHash)> {
        self.draft.pages().iter().zip(self.digests.iter().copied())
    }
}
