// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared structural parsing of field-assigned numeric text.

use crate::raw_transcription::RawField;
use tallyline_shared_kernel::api::model::{PricePerScu, ScuQuantity};

/// The active layout profile's price precision policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalPrices {
    /// Prices without magnitude suffixes must be whole aUEC.
    WholeOnly,
    /// The layout profile permits fractional aUEC prices.
    Allowed,
}

/// Numeric candidates without scoring, validation or confidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericReading<T> {
    /// Literal and uncertain substituted candidates remain distinguishable.
    Candidates {
        /// Exact digit reading, if the text contains only digits and separators.
        raw: Option<T>,
        /// Reading after replacing the documented letter-digit confusables.
        substituted: Option<T>,
        /// Zero-based character positions in the original field that were replaced.
        confusable_positions: Vec<usize>,
    },
    /// The text cannot establish a supported numeric candidate.
    Unreadable,
    /// A decimal-looking price conflicts with the active whole-price profile.
    Inconsistent,
}

/// Parses unit-free quantity text through the shared structural number parser.
#[must_use]
pub fn parse_quantity_text(text: &RawField<String>) -> NumericReading<ScuQuantity> {
    match text {
        RawField::Read(number) => quantity(number),
        RawField::Unreadable => NumericReading::Unreadable,
    }
}

/// Parses glyph-free and unit-free price text through the shared number parser.
#[must_use]
pub fn parse_price_text(
    text: &RawField<String>,
    decimals: DecimalPrices,
) -> NumericReading<PricePerScu> {
    match text {
        RawField::Read(number) => price(number, decimals),
        RawField::Unreadable => NumericReading::Unreadable,
    }
}

pub(crate) fn quantity(text: &str) -> NumericReading<ScuQuantity> {
    parse(text, DecimalPrices::WholeOnly, QuantityKind::Scu)
}

pub(crate) fn price(text: &str, decimals: DecimalPrices) -> NumericReading<PricePerScu> {
    parse(text, decimals, QuantityKind::Price)
}

#[derive(Clone, Copy)]
enum QuantityKind {
    Price,
    Scu,
}

fn parse<T: std::str::FromStr>(
    text: &str,
    decimals: DecimalPrices,
    kind: QuantityKind,
) -> NumericReading<T> {
    let Some(NormalisedNumber {
        spelling,
        positions,
        decimal,
        magnitude,
    }) = normalise(text)
    else {
        return NumericReading::Unreadable;
    };
    if decimal {
        match kind {
            QuantityKind::Scu => return NumericReading::Unreadable,
            QuantityKind::Price if decimals == DecimalPrices::WholeOnly && magnitude == 0 => {
                return NumericReading::Inconsistent;
            }
            QuantityKind::Price => (),
        }
    }
    let Ok(value) = spelling.parse::<T>() else {
        return NumericReading::Unreadable;
    };
    if positions.is_empty() {
        NumericReading::Candidates {
            raw: Some(value),
            substituted: None,
            confusable_positions: positions,
        }
    } else {
        NumericReading::Candidates {
            raw: None,
            substituted: Some(value),
            confusable_positions: positions,
        }
    }
}

struct NormalisedNumber {
    spelling: String,
    positions: Vec<usize>,
    decimal: bool,
    magnitude: u8,
}

pub(crate) fn confusable_digit(character: char) -> Option<char> {
    match character {
        'B' => Some('8'),
        'O' | 'D' | 'Q' => Some('0'),
        'S' => Some('5'),
        'I' | 'l' | '|' => Some('1'),
        'Z' => Some('2'),
        'G' => Some('6'),
        _ => None,
    }
}

pub(crate) const MAX_NUMBER_BYTES: usize = 128;

pub(crate) fn scu_body(body: &str) -> bool {
    !body.ends_with(['c', 'µ', 'μ'])
}

fn normalise(text: &str) -> Option<NormalisedNumber> {
    if text.is_empty() || text.len() > MAX_NUMBER_BYTES {
        return None;
    }
    let (body, magnitude) = if let Some(body) = text.strip_suffix('K') {
        (body, 3)
    } else if let Some(body) = text.strip_suffix('M') {
        (body, 6)
    } else {
        (text, 0)
    };
    let mut mapped = String::with_capacity(body.len());
    let mut positions = Vec::new();
    for (position, character) in body.chars().enumerate() {
        let digit = match character {
            '0'..='9' | ',' | '.' | ' ' => character,
            _ => confusable_digit(character)?,
        };
        if digit != character {
            positions.push(position);
        }
        mapped.push(digit);
    }
    let mut groups = mapped.split([',', '.', ' ']).peekable();
    let first = groups.next()?;
    if first.is_empty() {
        return None;
    }
    let mut spelling = String::with_capacity(mapped.len() + 2);
    spelling.push_str(first);
    let mut decimal = false;
    let mut grouping = None;
    let mut separators = mapped.bytes().filter(|byte| !byte.is_ascii_digit());
    while let Some(group) = groups.next() {
        let separator = separators.next()?;
        match group.len() {
            3 if first.len() <= 3 && *grouping.get_or_insert(separator) == separator => (),
            1 | 2
                if groups.peek().is_none() && separator != b' ' && grouping != Some(separator) =>
            {
                spelling.push('.');
                decimal = true;
            }
            _ => return None,
        }
        spelling.push_str(group);
    }
    if magnitude > 0 {
        spelling.push('e');
        spelling.push(char::from(b'0' + magnitude));
    }
    Some(NormalisedNumber {
        spelling,
        positions,
        decimal,
        magnitude,
    })
}
