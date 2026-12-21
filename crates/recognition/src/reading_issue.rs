// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal numeric values available for human review.

use crate::numeric_fields::{CardNumbers, FieldMatch};
use crate::numeric_reading::NumericReading;
use crate::price_token::PriceToken;
use crate::quantity_token::QuantityBoundary;
use tallyline_shared_kernel::api::model::{PricePerScu, ScuQuantity};

/// Reason to withhold an unconfirmed numeric value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingIssue {
    /// The expected field was absent.
    Missing,
    /// Competing boxes occupy the same role.
    Multiple,
    /// A character or the start of the amount is uncertain.
    Digits,
    /// The decimal precision conflicts with the active profile.
    Precision,
    /// No numeric spelling passed the parser.
    Unreadable,
    /// The first digit could be the currency symbol.
    Currency,
}

impl CardNumbers {
    /// Returns one literal price candidate for review.
    ///
    /// # Errors
    /// Reports absent, competing or uncertain price evidence.
    pub fn literal_price(&self) -> Result<PricePerScu, ReadingIssue> {
        match one(&self.price)? {
            PriceToken::AsRead(reading) | PriceToken::CurrencyGlyph(reading) => literal(reading),
            PriceToken::Ambiguous { .. } => Err(ReadingIssue::Currency),
        }
    }

    /// Returns one literal quantity candidate with an intact boundary.
    ///
    /// # Errors
    /// Reports absent, competing or uncertain quantity evidence.
    pub fn literal_quantity(&self) -> Result<ScuQuantity, ReadingIssue> {
        let token = one(&self.quantity)?;
        match token.boundary {
            QuantityBoundary::Intact => literal(&token.reading),
            QuantityBoundary::ExcludedLeadingGroup => Err(ReadingIssue::Digits),
        }
    }
}

fn one<T>(field: &FieldMatch<T>) -> Result<&T, ReadingIssue> {
    match field {
        FieldMatch::Missing => Err(ReadingIssue::Missing),
        FieldMatch::Ambiguous(_) => Err(ReadingIssue::Multiple),
        FieldMatch::Single(candidate) => Ok(&candidate.reading),
    }
}

fn literal<T: Copy>(reading: &NumericReading<T>) -> Result<T, ReadingIssue> {
    match reading {
        NumericReading::Candidates {
            raw: Some(number),
            substituted: None,
            confusable_positions,
        } if confusable_positions.is_empty() => Ok(*number),
        NumericReading::Candidates { .. } => Err(ReadingIssue::Digits),
        NumericReading::Inconsistent => Err(ReadingIssue::Precision),
        NumericReading::Unreadable => Err(ReadingIssue::Unreadable),
    }
}
