// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inputs and results for a single recognised price.

use crate::confidence::{Confidence, SendThreshold};
use crate::digit_evidence::DigitEvidence;
use crate::numeric_reading::DecimalPrices;
use crate::price_token::PriceGeometry;
use crate::text_height::TextSize;
use crate::tone_profile::ToneFindings;
use tallyline_reference_data::api::model::PriceReferenceSource;
use tallyline_shared_kernel::api::model::PricePerScu;

/// One supplied price token and its original digit evidence.
pub struct PriceObservation<'a> {
    /// Complete original text including the unit.
    pub token: &'a str,
    /// One item per digit or mapped letter, excluding punctuation, magnitude and unit.
    pub digits: &'a [DigitEvidence],
    /// Permitted decimal precision of the layout.
    pub decimals: DecimalPrices,
    /// Position of the leading glyph relative to the first character.
    pub geometry: Option<&'a PriceGeometry>,
    /// Measured source-space legibility.
    pub size: TextSize,
    /// Measured tone of the region containing the digits.
    pub tone: ToneFindings,
}

/// Evidence supporting one proposed price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceBasis {
    /// The digits did not require a change.
    AsRead,
    /// Only the reference price favours the changed value.
    PriorOnly,
    /// A unique shape resolves every uncertain digit.
    Witnessed,
    /// A mapped letter needs independent confirmation.
    Substitution,
}

impl PriceBasis {
    pub(crate) const fn literal(substitution: bool) -> Self {
        if substitution {
            Self::Substitution
        } else {
            Self::AsRead
        }
    }
}

/// Exact comparison of a proposed price against the available band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceMatch {
    /// Comparable price is inside the band.
    WithinTolerance,
    /// Preserve the original value for deviation review.
    OutOfTolerance,
    /// No comparable observation or average exists.
    NoReference,
}

/// One proposed price before report review.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceProposal {
    value: PricePerScu,
    basis: PriceBasis,
    comparison: PriceMatch,
    search: PriceMatch,
    reference: Option<PriceReferenceSource>,
    confidence: Confidence,
}

impl PriceProposal {
    pub(crate) fn new(
        value: PricePerScu,
        basis: PriceBasis,
        confidence: Confidence,
        comparison: PriceMatch,
        search: PriceMatch,
        reference: Option<PriceReferenceSource>,
        size: TextSize,
    ) -> Self {
        let confidence = match size {
            TextSize::Normal => confidence,
            TextSize::SmallText => confidence.lower(Confidence::CONFIRM),
            TextSize::TextTooSmall | TextSize::Unmeasured => Confidence::CORRECT,
        };
        Self {
            value,
            basis,
            confidence,
            comparison,
            search,
            reference,
        }
    }

    /// Returns the origin of the comparison band, when present.
    #[must_use]
    pub const fn reference(self) -> Option<PriceReferenceSource> {
        self.reference
    }

    /// Returns the evidence behind this choice.
    #[must_use]
    pub const fn basis(self) -> PriceBasis {
        self.basis
    }

    /// Returns the price comparison independently of reading confidence.
    #[must_use]
    pub const fn comparison(self) -> PriceMatch {
        self.comparison
    }

    /// Returns whether any surviving candidate fit the band before fallback.
    #[must_use]
    pub const fn search(self) -> PriceMatch {
        self.search
    }

    /// Checks local evidence and tolerance before report gates.
    #[must_use]
    pub fn eligible_at(self, threshold: SendThreshold) -> bool {
        matches!(self.basis, PriceBasis::AsRead | PriceBasis::Witnessed)
            && self.search != PriceMatch::OutOfTolerance
            && threshold.permits(self.confidence)
    }

    /// Returns the exact proposed amount.
    #[must_use]
    pub const fn value(self) -> PricePerScu {
        self.value
    }

    /// Returns confidence after local tone and text-size limits.
    #[must_use]
    pub const fn confidence(self) -> Confidence {
        self.confidence
    }
}

/// Price assessment without editing or approving the field.
#[derive(Clone, Debug, PartialEq)]
pub enum PriceDecision {
    /// A single proposal.
    Proposed(PriceProposal),
    /// Several distinct prices require selection.
    Ambiguous(Vec<PricePerScu>),
    /// The complete set of spellings exceeds the field limit.
    LimitExceeded,
    /// A price comparison would lose precision.
    PrecisionUnavailable,
    /// A decimal spelling conflicts with the active layout.
    Inconsistent(TextSize),
    /// No reliable price can be supplied.
    Unreadable,
}

impl PriceDecision {
    /// Returns the score of the proposal or review condition.
    #[must_use]
    pub const fn confidence(&self) -> Confidence {
        match self {
            Self::Proposed(price) => price.confidence(),
            Self::Inconsistent(TextSize::Normal | TextSize::SmallText) => Confidence::CONFIRM,
            Self::Inconsistent(TextSize::TextTooSmall | TextSize::Unmeasured) => {
                Confidence::CORRECT
            }
            Self::Ambiguous(_) => Confidence::SELECT,
            Self::LimitExceeded | Self::PrecisionUnavailable | Self::Unreadable => {
                Confidence::CORRECT
            }
        }
    }

    /// Returns a proposal only for a single selection.
    #[must_use]
    pub const fn proposal(&self) -> Option<PriceProposal> {
        match self {
            Self::Proposed(price) => Some(*price),
            Self::Ambiguous(_)
            | Self::Inconsistent(_)
            | Self::LimitExceeded
            | Self::PrecisionUnavailable
            | Self::Unreadable => None,
        }
    }
}
