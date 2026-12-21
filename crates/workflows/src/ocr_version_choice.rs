// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report-level patch decisions tied to the saved captures and one uninterrupted release.

use crate::api::model::{GroupVersion, OcrDraft, OcrDraftError};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{CaptureInstant, GameVersion, VersionAtCapture};
use tallyline_shared_kernel::api::model::Timestamp;

/// A patch observed around the report and still published in the same environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrVersionChoice<'a> {
    label: GameVersion<'a>,
    since: Timestamp,
}

impl<'a> OcrVersionChoice<'a> {
    /// Returns the exact published label.
    #[must_use]
    pub fn label(self) -> GameVersion<'a> {
        self.label
    }

    /// Returns the first observation of this uninterrupted publication.
    #[must_use]
    pub fn since(self) -> Timestamp {
        self.since
    }
}

impl From<OcrVersionChoice<'_>> for OcrVersionApproval {
    fn from(choice: OcrVersionChoice<'_>) -> Self {
        Self {
            label: choice.label.as_str().to_owned(),
            since: choice.since,
        }
    }
}

/// A local selection inside the digest of one report and its source records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrVersionApproval {
    label: String,
    since: Timestamp,
}

impl OcrVersionApproval {
    /// Restores saved evidence without deciding whether it still applies.
    ///
    /// # Errors
    /// Refuses a blank version label.
    pub fn restore(label: String, since: Timestamp) -> Result<Self, OcrDraftError> {
        GameVersion::new(&label).map_err(|_| OcrDraftError::Invalid)?;
        Ok(Self { label, since })
    }

    /// Returns the label as it was selected.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns the start of the selected publication.
    #[must_use]
    pub fn since(&self) -> Timestamp {
        self.since
    }

    fn matches(&self, choice: OcrVersionChoice<'_>) -> bool {
        self.since == choice.since && self.label == choice.label.as_str()
    }
}

/// Current game version evidence for a report, independent of other release gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcrVersionState<'a> {
    /// No history has arrived.
    Waiting,
    /// The environment is missing or at least one source cannot be dated.
    Unknown,
    /// No current label for the target.
    Unpublished,
    /// No report instant supports the newest published label.
    Obsolete(GameVersion<'a>),
    /// No later observation brackets at least one source yet.
    Provisional(GameVersion<'a>),
    /// The dated evidence agrees with this publication.
    Current(GameVersion<'a>),
    /// An uncertain attribution requires an explicit selection.
    Choose(OcrVersionChoice<'a>),
    /// The exact selection still matches the current publication.
    Confirmed(GameVersion<'a>),
}

impl OcrDraft {
    /// Reassesses every source at its original time against the frozen target's history.
    #[must_use]
    pub fn version_state<'a>(&self, history: &'a GameVersionHistory) -> OcrVersionState<'a> {
        let Some(environment) = self.reference_environment() else {
            return OcrVersionState::Unknown;
        };
        if !history.has_observations() {
            return OcrVersionState::Waiting;
        }
        let Some((label, since)) = history.latest_publication(environment) else {
            return OcrVersionState::Unpublished;
        };
        let images = self
            .pages
            .iter()
            .map(|page| page.image.origin().time.instant());
        let earlier = self
            .review
            .earlier
            .iter()
            .map(|value| CaptureInstant::Certain(value.time));
        let mut provisional = false;
        let mut supported = false;
        let mut needs_choice = false;
        for instant in images.chain(earlier) {
            let dated = history.at_capture(environment, instant);
            provisional |= matches!(dated, Some(VersionAtCapture::Provisional(_)));
            match dated {
                None | Some(VersionAtCapture::Unknown) => return OcrVersionState::Unknown,
                Some(VersionAtCapture::Certain(value) | VersionAtCapture::Provisional(value)) => {
                    supported |= value == label;
                    needs_choice |= value != label;
                }
                Some(VersionAtCapture::Uncertain {
                    version,
                    alternative,
                }) => {
                    supported |= version == label || alternative == Some(label);
                    needs_choice = true;
                }
            }
        }
        match self.saved_version() {
            GroupVersion::Certain(saved) if saved != label => {
                return OcrVersionState::Obsolete(label);
            }
            GroupVersion::Certain(_) => {}
            GroupVersion::Provisional(saved) => needs_choice |= saved != label,
            GroupVersion::Uncertain | GroupVersion::Unknown => needs_choice = true,
        }
        if !supported {
            return OcrVersionState::Obsolete(label);
        }
        if !needs_choice {
            return if provisional {
                OcrVersionState::Provisional(label)
            } else {
                OcrVersionState::Current(label)
            };
        }
        let choice = OcrVersionChoice { label, since };
        if self
            .review
            .version
            .as_ref()
            .is_some_and(|saved| saved.matches(choice))
        {
            OcrVersionState::Confirmed(label)
        } else {
            OcrVersionState::Choose(choice)
        }
    }

    pub(crate) fn confirm_version(
        &mut self,
        history: &GameVersionHistory,
        selected: &OcrVersionApproval,
    ) -> Result<(), OcrDraftError> {
        match self.version_state(history) {
            OcrVersionState::Choose(choice) if selected.matches(choice) => {
                self.review.version = Some(selected.clone());
                Ok(())
            }
            OcrVersionState::Choose(_)
            | OcrVersionState::Obsolete(_)
            | OcrVersionState::Unpublished => Err(OcrDraftError::Conflict),
            OcrVersionState::Waiting
            | OcrVersionState::Unknown
            | OcrVersionState::Provisional(_)
            | OcrVersionState::Current(_)
            | OcrVersionState::Confirmed(_) => Err(OcrDraftError::Invalid),
        }
    }
}
