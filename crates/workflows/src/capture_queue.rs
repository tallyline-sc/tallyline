// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture admission and explicit channel and time choices for one application session.

mod shop_source;

use crate::api::model::{GroupVersion, OcrDraft, OcrVersionState, VersionComparison};
use crate::observe_game_versions;
pub use shop_source::{ShopContinuity, ShopSource};
use std::collections::{BTreeSet, HashMap};
use std::ops::Bound::{Excluded, Unbounded};
use tallyline_capture::api::model::{FolderAssignment, FrozenAssignment, ImportedCapture};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment, ObservationError};
use tallyline_reference_data::api::model::ReferenceDataRefreshed;
use tallyline_shared_kernel::api::model::{CaptureId, ObservationAgeSettings, Timestamp};

/// Scope of a one-shot confirmation of the displayed capture time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureTimeCheck {
    /// Only keep a time that is still within the release window.
    Current,
    /// Keep the exact time explicitly accepted after the expiry warning.
    AcceptExpired(Timestamp),
}

/// Reason to return a capture time to the editor without writing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureTimeLimit {
    /// The chosen time is later than the worker clock.
    Future,
    /// The time exceeds the release window without a matching decision.
    Expired,
}

impl CaptureTimeCheck {
    /// Checks the chosen instant at the worker's write boundary.
    ///
    /// # Errors
    /// Rejects future times and expired times without explicit consent for that instant.
    pub fn validate(self, at: Timestamp, now: Timestamp) -> Result<(), CaptureTimeLimit> {
        if at > now {
            return Err(CaptureTimeLimit::Future);
        }
        if ObservationAgeSettings::hard_cutoff(now).is_some_and(|cutoff| at < cutoff)
            && self != Self::AcceptExpired(at)
        {
            return Err(CaptureTimeLimit::Expired);
        }
        Ok(())
    }
}

/// A choice does not apply to the current queue entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCaptureChoice;

/// A queued image and the replacement proposed by a channel or time choice.
pub struct CaptureChoice {
    expected: ImportedCapture,
    chosen: ImportedCapture,
}

impl CaptureChoice {
    /// Returns the identity, time and channel assignment that the write must still match.
    #[must_use]
    pub const fn expected(&self) -> ImportedCapture {
        self.expected
    }

    /// Returns the exact user selection to store.
    #[must_use]
    pub const fn chosen(&self) -> ImportedCapture {
        self.chosen
    }
}

/// Admitted images in arrival order, classified lazily against successful fetches.
#[derive(Default)]
pub struct CaptureQueue {
    history: GameVersionHistory,
    images: Vec<ImportedCapture>,
    positions: HashMap<CaptureId, usize>,
    pending: BTreeSet<usize>,
}

impl CaptureQueue {
    /// Returns the current zero-based position of a queued capture, including pending choices.
    #[must_use]
    pub fn position(&self, id: CaptureId) -> Option<usize> {
        self.positions.get(&id).copied()
    }

    /// Removes only the captures committed to a Draft, preserving admission order and history.
    pub fn remove_committed(&mut self, ids: &[CaptureId]) {
        for id in ids {
            self.positions.remove(id);
        }
        if self.positions.len() == self.images.len() {
            return;
        }
        self.pending.clear();
        let mut next = 0;
        self.images.retain(|image| {
            let Some(position) = self.positions.get_mut(&image.origin().id) else {
                return false;
            };
            *position = next;
            if matches!(image.assignment(), FrozenAssignment::Pending(_)) {
                self.pending.insert(next);
            }
            next += 1;
            true
        });
    }

    /// Keeps the first admission and channel decision for each content identity.
    pub fn admit(&mut self, image: ImportedCapture) {
        self.positions.entry(image.origin().id).or_insert_with(|| {
            let position = self.images.len();
            if matches!(image.assignment(), FrozenAssignment::Pending(_)) {
                self.pending.insert(position);
            }
            self.images.push(image);
            position
        });
    }

    /// Counts images awaiting a confirmed channel after the first version observation.
    #[must_use]
    pub fn pending_image_count(&self) -> usize {
        if self.history.has_observations() {
            self.pending.len()
        } else {
            0
        }
    }

    /// Returns the next pending image's zero-based position, wrapping once past the end.
    /// The current image is never its own destination.
    #[must_use]
    pub fn next_pending_image_index(&self, current: usize) -> Option<usize> {
        if !self.history.has_observations() {
            return None;
        }
        self.pending
            .range((Excluded(current), Unbounded))
            .next()
            .or_else(|| self.pending.first())
            .copied()
            .filter(|&position| position != current)
    }

    /// Updates both version histories from a committed refresh.
    ///
    /// # Errors
    /// Rejects inconsistent, conflicting or regressing observations without changing the queue.
    pub fn observe(&mut self, event: &ReferenceDataRefreshed) -> Result<(), ObservationError> {
        observe_game_versions::observe_game_versions(&mut self.history, event)
    }

    /// Evaluates a saved report against the same history as the capture queue.
    #[must_use]
    pub fn version_state(&self, draft: &OcrDraft) -> OcrVersionState<'_> {
        draft.version_state(&self.history)
    }

    /// Compares the report's frozen environment and version with the latest successful fetch.
    #[must_use]
    pub fn compare_version(&self, draft: &OcrDraft) -> VersionComparison<'_> {
        let Some(environment) = draft.reference_environment() else {
            return VersionComparison::Unresolved;
        };
        if !self.history.has_observations() {
            return VersionComparison::Waiting;
        }
        let Some(latest) = self.history.latest(environment) else {
            return VersionComparison::Unpublished;
        };
        match draft.saved_version() {
            GroupVersion::Unknown | GroupVersion::Uncertain => VersionComparison::Unresolved,
            GroupVersion::Certain(label) | GroupVersion::Provisional(label) => {
                if label == latest {
                    VersionComparison::Matches
                } else {
                    VersionComparison::Changed(latest)
                }
            }
        }
    }

    /// Yields each image's current assignment at its attributed capture instant.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = FolderAssignment<'_>> {
        self.images.iter().map(|image| image.resolve(&self.history))
    }

    /// Binds the explicit choice to just the addressed image using the active mapping.
    ///
    /// # Errors
    /// Rejects absent, waiting or already assigned images.
    pub fn assign(
        &mut self,
        id: CaptureId,
        channel: GameEnvironment,
        mapping: &EnvironmentMapping,
    ) -> Result<(), InvalidCaptureChoice> {
        let choice = self.prepare_assignment(id, channel, mapping)?;
        self.confirm_assignment(choice)
    }

    /// Freezes the displayed mapping without making the image ready for recognition.
    ///
    /// # Errors
    /// Rejects absent, waiting or already assigned images.
    pub fn prepare_assignment(
        &self,
        id: CaptureId,
        channel: GameEnvironment,
        mapping: &EnvironmentMapping,
    ) -> Result<CaptureChoice, InvalidCaptureChoice> {
        let image = self.image(id).ok_or(InvalidCaptureChoice)?;
        let FolderAssignment::EnvironmentPending(pending) = image.resolve(&self.history) else {
            return Err(InvalidCaptureChoice);
        };
        Ok(CaptureChoice {
            expected: image,
            chosen: pending.choose(channel, mapping),
        })
    }

    fn image(&self, id: CaptureId) -> Option<ImportedCapture> {
        self.images.get(self.position(id)?).copied()
    }

    /// Proposes the shown or an earlier time for a ready image with uncertain time.
    #[must_use]
    pub fn prepare_time(&self, id: CaptureId, at: Timestamp) -> Option<CaptureChoice> {
        let expected = self.image(id)?;
        let FolderAssignment::Ready(_) = expected.resolve(&self.history) else {
            return None;
        };
        Some(CaptureChoice {
            expected,
            chosen: expected.confirm_time(at)?,
        })
    }

    /// Applies a committed channel or time choice without consulting later channel settings.
    ///
    /// # Errors
    /// Rejects a changed or missing image or a queue without version evidence.
    pub fn confirm_assignment(
        &mut self,
        choice: CaptureChoice,
    ) -> Result<(), InvalidCaptureChoice> {
        let position = self
            .position(choice.expected.origin().id)
            .ok_or(InvalidCaptureChoice)?;
        let image = self.images.get_mut(position).ok_or(InvalidCaptureChoice)?;
        if image.origin() != choice.expected.origin()
            || image.assignment() != choice.expected.assignment()
            || !self.history.has_observations()
        {
            return Err(InvalidCaptureChoice);
        }
        self.pending.remove(&position);
        *image = choice.chosen;
        Ok(())
    }
}
