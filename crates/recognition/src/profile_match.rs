// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection of a layout from independent measurements on the same capture.

use crate::anchor_evidence::{AnchorEvidence, LocateMiss};
use crate::anchor_labels::{self, AnchorReadError, TextDetector};
use crate::anchor_search::AnchorSettings;
use crate::shop_frame::{FrameFit, TerminalSearch};
use crate::shop_profile::TerminalProfile;
use tallyline_shared_kernel::api::model::ImageRaster;

const MAX_PROFILES: usize = 8;

/// The reason a capture needs explicit layout review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileMiss {
    /// Neither measurements nor a profile projection supplied both panels.
    Unmatched(LocateMiss),
    /// More than one layout offers the strongest available evidence.
    Ambiguous,
}

/// The unique measured layout or a separate candidate for mandatory review.
pub struct ProfileMatch<'image> {
    result: Result<TerminalSearch<'image>, (ProfileMiss, AnchorEvidence)>,
}

impl<'image> ProfileMatch<'image> {
    /// Returns final labels and structure clues even if the layout is unresolved.
    #[must_use]
    pub const fn evidence(&self) -> &AnchorEvidence {
        match &self.result {
            Ok(search) => search.evidence(),
            Err((_, evidence)) => evidence,
        }
    }

    /// Reports why neither measurements nor a preview resolved the layout.
    #[must_use]
    pub fn miss(&self) -> Option<ProfileMiss> {
        self.result.as_ref().err().map(|(reason, _)| *reason)
    }

    /// Returns a search only when a single profile explains both measured frames.
    #[must_use]
    pub fn measured(&self) -> Option<&TerminalSearch<'image>> {
        self.for_review()
            .filter(|search| search.profile_preview().is_none())
    }

    /// Returns the unique pair for masked review, preserving any estimated geometry.
    #[must_use]
    pub fn for_review(&self) -> Option<&TerminalSearch<'image>> {
        self.result.as_ref().ok()
    }
}

/// Compares the supplied layouts against one final anchor pass.
///
/// # Errors
/// Rejects counts outside 1..=8 before reading and discards incomplete passes.
pub fn match_terminal_profiles<'image>(
    source: &'image ImageRaster,
    settings: AnchorSettings,
    detector: &mut dyn TextDetector,
    profiles: &[TerminalProfile],
) -> Result<ProfileMatch<'image>, AnchorReadError> {
    if !(1..=MAX_PROFILES).contains(&profiles.len()) {
        return Err(AnchorReadError::ProfileCount);
    }
    let evidence = anchor_labels::find_text_anchors(source, settings, detector)?;
    let mut measured = None;
    let mut preview = None;
    let mut competing_previews = false;
    for &profile in profiles {
        let fit = FrameFit::measure(source, &evidence, profile);
        if fit.complete() {
            if measured.replace(fit).is_some() {
                return Ok(ProfileMatch {
                    result: Err((ProfileMiss::Ambiguous, evidence)),
                });
            }
        } else if fit.has_preview() && preview.replace(fit).is_some() {
            competing_previews = true;
        }
    }
    let result = match (measured, preview) {
        (Some(pair), _) => Ok(pair.finish(evidence)),
        (None, Some(_)) if competing_previews => Err((ProfileMiss::Ambiguous, evidence)),
        (None, Some(pair)) => Ok(pair.finish(evidence)),
        (None, None) => Err((
            ProfileMiss::Unmatched(evidence.after_failed_location()),
            evidence,
        )),
    };
    Ok(ProfileMatch { result })
}
