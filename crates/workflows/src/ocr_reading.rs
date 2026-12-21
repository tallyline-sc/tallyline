// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review cues for saved values and unscored alternatives on an original card.

use crate::ocr_draft::{OcrCard, OcrField};
use std::collections::BTreeSet;
use tallyline_recognition::api::model::{
    FieldMatch, NumericReading, PriceToken, QuantityBoundary, ReadingIssue,
};
use tallyline_shared_kernel::api::model::{PricePerScu, ScuQuantity};

/// Evidence behind a saved working amount, independent of price or stock deviation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingCheck {
    /// A typed correction has no recognition score.
    Entered,
    /// The literal reading has no calibrated confidence assessment.
    Unassessed,
    /// The draft has no selected or entered amount.
    Unset,
    /// The observed price cannot be used as a positive unit price.
    ZeroPrice,
    /// No reliable literal is available for this field.
    Correct,
    /// Distinct alternatives need human comparison.
    Select,
}

impl ReadingCheck {
    /// Classifies the exact working field without inferring confidence from its value.
    #[must_use]
    pub fn working<T>(field: Option<&OcrField<T>>) -> Self {
        match field {
            Some(field) if field.source.is_some() => Self::Unassessed,
            Some(_) => Self::Entered,
            None => Self::Unset,
        }
    }
}

/// One valid amount in a specific image region.
#[derive(Debug, PartialEq, Eq)]
pub struct ReadingArea<T> {
    /// Zero-based index in the field's region list.
    pub index: usize,
    /// An unassessed interpretation of this region.
    pub value: T,
}

/// Suggested checks and unselected numeric hypotheses in observation order.
#[derive(Debug, PartialEq, Eq)]
pub struct OriginalReading<T> {
    /// Review cue independent of any previous market value.
    pub check: ReadingCheck,
    /// Distinct possible values, including uncertain character substitutions.
    pub alternatives: Vec<T>,
    /// Per-region provenance, including repeated amounts in separate regions.
    pub areas: Vec<ReadingArea<T>>,
}

impl<T: Copy + Ord> OriginalReading<T> {
    fn new(
        observed: Result<T, ReadingIssue>,
        valid: impl Fn(T) -> bool,
        readings: impl Iterator<Item = (usize, T)>,
    ) -> Self {
        let mut alternatives = Vec::new();
        let mut areas = Vec::new();
        let check = match observed {
            Ok(value) if valid(value) => ReadingCheck::Unassessed,
            Ok(_) => ReadingCheck::ZeroPrice,
            Err(ReadingIssue::Missing | ReadingIssue::Unreadable | ReadingIssue::Precision) => {
                ReadingCheck::Correct
            }
            Err(ReadingIssue::Multiple | ReadingIssue::Digits | ReadingIssue::Currency) => {
                let mut seen = BTreeSet::new();
                for (index, value) in readings.filter(|&(_, value)| valid(value)) {
                    areas.push(ReadingArea { index, value });
                    if seen.insert(value) {
                        alternatives.push(value);
                    }
                }
                if alternatives.len() > 1 {
                    ReadingCheck::Select
                } else {
                    ReadingCheck::Correct
                }
            }
        };
        Self {
            check,
            alternatives,
            areas,
        }
    }
}

fn candidates<T>(field: &FieldMatch<T>) -> impl Iterator<Item = &T> {
    let boxes = match field {
        FieldMatch::Missing => &[][..],
        FieldMatch::Single(candidate) => std::slice::from_ref(candidate),
        FieldMatch::Ambiguous(boxes) => boxes.as_slice(),
    };
    boxes.iter().map(|candidate| &candidate.reading)
}

fn amounts<T: Copy>(reading: &NumericReading<T>) -> impl Iterator<Item = T> {
    match reading {
        NumericReading::Candidates {
            raw, substituted, ..
        } => [*raw, *substituted],
        NumericReading::Inconsistent | NumericReading::Unreadable => [None, None],
    }
    .into_iter()
    .flatten()
}

impl OcrCard {
    /// Compares the distinct positive interpretations of the original price boxes.
    #[must_use]
    pub fn price_check(&self) -> OriginalReading<PricePerScu> {
        let prices = candidates(&self.numbers.price)
            .enumerate()
            .flat_map(|(index, token)| {
                let hypotheses = match token {
                    PriceToken::AsRead(reading) | PriceToken::CurrencyGlyph(reading) => {
                        [Some(reading), None]
                    }
                    PriceToken::Ambiguous {
                        as_read,
                        without_glyph,
                    } => [Some(as_read), Some(without_glyph)],
                };
                hypotheses
                    .into_iter()
                    .flatten()
                    .flat_map(amounts)
                    .map(move |value| (index, value))
            });
        OriginalReading::new(self.row.price.value, |price| !price.is_zero(), prices)
    }

    /// Preserves a literal zero and excludes quantities with a truncated leading group.
    #[must_use]
    pub fn stock_check(&self) -> OriginalReading<ScuQuantity> {
        let quantities = candidates(&self.numbers.quantity)
            .enumerate()
            .filter(|(_, token)| token.boundary == QuantityBoundary::Intact)
            .flat_map(|(index, token)| amounts(&token.reading).map(move |value| (index, value)));
        OriginalReading::new(self.row.quantity.value, |_| true, quantities)
    }
}
