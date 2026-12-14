// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded variations of the original price spelling.

use crate::confidence::Confidence;
use crate::digit_evidence::{DigitEvidence, DigitThreshold};
use crate::digit_variants::Variants;
use crate::numeric_reading::{self, DecimalPrices, NumericReading};
use crate::price_decision::{PriceBasis, PriceDecision, PriceMatch, PriceObservation};
use crate::price_token::{self, Spellings};
use crate::text_height::TextSize;
use std::collections::BTreeMap;
use tallyline_shared_kernel::api::model::PricePerScu;

const MAX_VARIANTS: usize = 1_024;

#[derive(Clone, Copy)]
pub(crate) struct Candidate {
    pub(crate) basis: PriceBasis,
    pub(crate) confidence: Confidence,
}

impl Candidate {
    fn classify(prefix: Prefix, variants: &Variants, changed: bool, substitution: bool) -> Self {
        if prefix == Prefix::Known && variants.witnessed && !variants.unresolved {
            return Self {
                basis: PriceBasis::Witnessed,
                confidence: Confidence::WITNESSED,
            };
        }
        if changed || prefix == Prefix::Removed {
            return Self {
                basis: PriceBasis::PriorOnly,
                confidence: Confidence::CONFIRM,
            };
        }
        let basis = PriceBasis::literal(substitution);
        let confidence = if variants.unresolved || prefix == Prefix::Unclear {
            Confidence::CONFIRM
        } else {
            Confidence::CLEAN
        };
        Self { basis, confidence }
    }
}

pub(crate) enum Refusal {
    Limit,
    Inconsistent,
    Invalid,
}

#[derive(Default)]
pub(crate) struct Candidates {
    pub(crate) original: Option<PricePerScu>,
    contradicted: Option<PriceBasis>,
    pub(crate) values: BTreeMap<PricePerScu, Candidate>,
    prefix_alternative: Option<PricePerScu>,
    generated: usize,
}

impl Candidates {
    pub(crate) fn from_reading(
        reading: &PriceObservation<'_>,
        threshold: DigitThreshold,
    ) -> Result<Self, Refusal> {
        let candidates = Self::default();
        let add = |candidates: Self, number, digits, prefix| {
            candidates.add(number, digits, prefix, reading, threshold)
        };
        match price_token::spellings(reading.token, reading.geometry).ok_or(Refusal::Invalid)? {
            Spellings::AsRead(number) => add(candidates, number, reading.digits, Prefix::Known),
            Spellings::CurrencyGlyph {
                stripped,
                consumed_digit,
            } => {
                let digits = reading
                    .digits
                    .get(usize::from(consumed_digit)..)
                    .ok_or(Refusal::Invalid)?;
                add(candidates, stripped, digits, Prefix::Known)
            }
            Spellings::Ambiguous { number, stripped } => {
                let first = add(candidates, number, reading.digits, Prefix::Unclear)?;
                if reading.size == TextSize::TextTooSmall {
                    return Ok(first);
                }
                add(
                    first,
                    stripped,
                    reading.digits.get(1..).ok_or(Refusal::Invalid)?,
                    Prefix::Removed,
                )
            }
        }
    }

    pub(crate) fn candidate(
        &self,
        value: PricePerScu,
        comparison: PriceMatch,
    ) -> Option<Candidate> {
        if comparison != PriceMatch::WithinTolerance
            && let Some(basis) = self.contradicted
        {
            return Some(Candidate {
                basis,
                confidence: Confidence::CONFIRM,
            });
        }
        self.values.get(&value).copied()
    }

    pub(crate) fn without_reference(&self) -> Result<PricePerScu, PriceDecision> {
        let original = self.original.ok_or(PriceDecision::Unreadable)?;
        if let Some(other) = self.prefix_alternative
            && original != other
        {
            let mut both = vec![original, other];
            both.sort_unstable();
            return Err(PriceDecision::Ambiguous(both));
        }
        Ok(original)
    }

    fn add(
        mut self,
        number: &str,
        digits: &[DigitEvidence],
        prefix: Prefix,
        reading: &PriceObservation<'_>,
        threshold: DigitThreshold,
    ) -> Result<Self, Refusal> {
        let Some((value, substitution)) = amount(number, reading.decimals)? else {
            return Ok(self);
        };
        let mut spelling = number.as_bytes().to_vec();
        let variants = Variants::new(
            &mut spelling,
            digits,
            threshold,
            reading.size,
            prefix == Prefix::Unclear,
        )
        .ok_or(Refusal::Invalid)?;
        let count = variants.count().ok_or(Refusal::Limit)?;
        self.generated = self.generated.checked_add(count).ok_or(Refusal::Limit)?;
        if self.generated > MAX_VARIANTS {
            return Err(Refusal::Limit);
        }
        if prefix == Prefix::Removed {
            self.prefix_alternative = Some(value);
        } else {
            self.original = Some(value);
            self.contradicted = variants
                .changed
                .then_some(PriceBasis::literal(substitution));
        }
        for rank in 0..count {
            let (variant, _) = amount(
                variants
                    .spelling(&mut spelling, rank)
                    .ok_or(Refusal::Invalid)?,
                reading.decimals,
            )?
            .ok_or(Refusal::Invalid)?;
            let candidate = Candidate::classify(prefix, &variants, variant != value, substitution);
            self.values.entry(variant).or_insert(candidate);
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prefix {
    Known,
    Unclear,
    Removed,
}

fn amount(text: &str, decimals: DecimalPrices) -> Result<Option<(PricePerScu, bool)>, Refusal> {
    match numeric_reading::price(text, decimals) {
        NumericReading::Candidates {
            raw, substituted, ..
        } => Ok(raw
            .or(substituted)
            .map(|value| (value, substituted.is_some()))),
        NumericReading::Unreadable => Ok(None),
        NumericReading::Inconsistent => Err(Refusal::Inconsistent),
    }
}
