// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Global commodity resolution independent of terminal assortments.

use crate::numeric_reading::{self, NumericReading};
use crate::quantity_token::{self, QuantityBoundary, QuantityLayout};
use tallyline_reference_data::api::model::{NameSettings, ReferenceSnapshot};
use tallyline_shared_kernel::api::model::CommodityId;

/// Candidate identities without any free reader text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameDecision {
    /// One identity passes the global name checks.
    Unique(CommodityId),
    /// A mandatory choice with no preselection.
    Ambiguous(Vec<CommodityId>),
    /// No supported name was found.
    Unmatched,
    /// A complete global comparison exceeded its resource bound.
    LimitExceeded,
}

impl NameDecision {
    pub(crate) fn candidates(&self) -> &[CommodityId] {
        match self {
            Self::Unique(id) => std::slice::from_ref(id),
            Self::Ambiguous(ids) => ids,
            Self::Unmatched | Self::LimitExceeded => &[],
        }
    }
}

/// Reader evidence for the entire name block.
#[derive(Clone, Copy)]
pub enum NameEvidence<'text> {
    /// All lines supplied with no uncertain glyph.
    Complete(&'text str),
    /// At least one character may be confusable.
    Uncertain(&'text str),
    /// A further line is present or has not been ruled out.
    Continuation(&'text str),
    /// A complete name with a quantity span supplied by layout.
    Glued {
        /// Whole text including the printed unit.
        token: &'text str,
        /// Name characters preceding the quantity.
        prefix: &'text str,
        /// Name characters following the unit.
        suffix: &'text str,
    },
}

/// Resolves card names against a single mapped environment.
pub struct CommodityResolver<'reference> {
    snapshot: &'reference ReferenceSnapshot,
    settings: NameSettings,
    localised: &'reference [(CommodityId, &'reference str)],
}

impl<'reference> CommodityResolver<'reference> {
    /// Uses every commodity independent of any terminal selection.
    #[must_use]
    pub const fn new(snapshot: &'reference ReferenceSnapshot, settings: NameSettings) -> Self {
        Self {
            snapshot,
            settings,
            localised: &[],
        }
    }

    /// Adds supplied spellings for identities in the same environment.
    #[must_use]
    pub const fn with_localised(
        mut self,
        names: &'reference [(CommodityId, &'reference str)],
    ) -> Self {
        self.localised = names;
        self
    }

    /// Returns the global decision with mandatory selection on uncertain evidence.
    #[must_use]
    pub fn resolve(&self, evidence: NameEvidence<'_>) -> NameDecision {
        match evidence {
            NameEvidence::Glued {
                token,
                prefix,
                suffix,
            } => self.glued(token, prefix, suffix),
            NameEvidence::Complete(text) => self.read(text, Certainty::Complete),
            NameEvidence::Uncertain(text) | NameEvidence::Continuation(text) => {
                self.read(text, Certainty::Review)
            }
        }
    }

    fn glued(&self, token: &str, prefix: &str, suffix: &str) -> NameDecision {
        if token.len() > numeric_reading::MAX_NUMBER_BYTES
            || prefix.len() > token.len()
            || suffix.len() > token.len()
            || prefix.trim().is_empty()
            || !prefix.chars().any(char::is_alphabetic)
            || prefix.ends_with(char::is_numeric)
            || !suffix.chars().all(char::is_alphabetic)
            || token.contains(['¤', '/'])
        {
            return NameDecision::Unmatched;
        }
        let Some(span) = token
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
        else {
            return NameDecision::Unmatched;
        };
        let name = self.read(&format!("{prefix}{suffix}"), Certainty::Complete);
        let parsed = quantity_token::parse_quantity_token(span, QuantityLayout::Isolated);
        if parsed.boundary == QuantityBoundary::Intact
            && matches!(parsed.reading, NumericReading::Candidates { .. })
        {
            name
        } else {
            NameDecision::Unmatched
        }
    }

    fn read(&self, text: &str, certainty: Certainty) -> NameDecision {
        let Ok(matches) = self
            .snapshot
            .commodity_name_matches(text, self.localised, self.settings)
        else {
            return NameDecision::LimitExceeded;
        };
        let candidates = match certainty {
            Certainty::Complete => matches.contenders(),
            Certainty::Review => matches.alternatives(),
        };
        match candidates.as_slice() {
            [] => NameDecision::Unmatched,
            [only] if certainty == Certainty::Complete => NameDecision::Unique(*only),
            _ => NameDecision::Ambiguous(candidates),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Certainty {
    Complete,
    Review,
}
