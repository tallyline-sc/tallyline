// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Located evidence and competing readings for one complete card.

use crate::price_token::{PriceGeometry, PriceToken};
use crate::quantity_token::{QuantityLayout, QuantityToken};

/// One transient OCR observation with the extent of its candidate numeric segment.
#[derive(Clone, Copy)]
pub struct NumericBox<'a> {
    /// Original transcription including its unit and any attached name fragments.
    pub text: &'a str,
    /// Clockwise shop-panel edge coordinates starting at the top left.
    pub corners: [[f64; 2]; 4],
    /// Currency and first-character spans in the same rectified line, if measured.
    pub price_geometry: Option<&'a PriceGeometry>,
    /// Independently matched name fragments for a glued quantity.
    pub quantity_layout: QuantityLayout<'a>,
}

/// Parsed observation located in the original detector pass.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldCandidate<T> {
    /// Zero-based index including skipped lines.
    pub line: usize,
    /// Clockwise corners in rectified shop coordinates starting at the top left.
    pub corners: [[f64; 2]; 4],
    /// Field-specific parser evidence.
    pub reading: T,
}

/// Evidence for one numeric field, including every competing observation.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldMatch<T> {
    /// No eligible observation.
    Missing,
    /// Exactly one observation, whose spelling can still be uncertain.
    Single(FieldCandidate<T>),
    /// Multiple observations in detector order, without a preferred value.
    Ambiguous(Vec<FieldCandidate<T>>),
}

/// Parsed evidence for one complete card in the current capture.
#[derive(Clone, Debug, PartialEq)]
pub struct CardNumbers {
    /// Zero-based candidate index from layout assessment.
    pub card_index: usize,
    /// Price-position evidence.
    pub price: FieldMatch<PriceToken>,
    /// Quantity-position evidence.
    pub quantity: FieldMatch<QuantityToken>,
}

impl<T> FieldMatch<T> {
    pub(crate) fn record(&mut self, line: usize, corners: [[f64; 2]; 4], reading: T) {
        let candidate = FieldCandidate {
            line,
            corners,
            reading,
        };
        *self = match std::mem::replace(self, Self::Missing) {
            Self::Missing => Self::Single(candidate),
            Self::Single(first) => Self::Ambiguous(vec![first, candidate]),
            Self::Ambiguous(mut existing) => {
                existing.push(candidate);
                Self::Ambiguous(existing)
            }
        };
    }
}
