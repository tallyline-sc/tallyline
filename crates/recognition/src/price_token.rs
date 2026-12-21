// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price-position OCR parsing with explicit evidence for a currency repair.

use std::ops::Range;

use crate::numeric_reading::{self, DecimalPrices, NumericReading};
use tallyline_shared_kernel::api::model::PricePerScu;

/// Half-open horizontal spans in the same rectified text box coordinates.
/// A span to the right of the mark must lie wholly inside the adjacent digit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceGeometry {
    /// Currency glyph box identified by layout.
    pub currency: Range<u32>,
    /// Mapped emitting frames of the first recognised character.
    pub first_character: Range<u32>,
}

/// Price hypotheses with positions relative to each numeric spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PriceToken {
    /// The number retains its first character.
    AsRead(NumericReading<PricePerScu>),
    /// A literal glyph or its aligned box witnesses the removal.
    CurrencyGlyph(NumericReading<PricePerScu>),
    /// Neither spelling establishes a price without further evidence.
    Ambiguous {
        /// Hypothesis that the first character is part of the price.
        as_read: NumericReading<PricePerScu>,
        /// Repair hypothesis that the first character is the currency glyph.
        without_glyph: NumericReading<PricePerScu>,
    },
}

/// Parses one OCR token in the price position without selecting an uncertain repair.
#[must_use]
pub fn parse_price_token(
    text: &str,
    decimals: DecimalPrices,
    geometry: Option<&PriceGeometry>,
) -> PriceToken {
    let parse = |text| numeric_reading::price(text, decimals);
    match spellings(text, geometry) {
        None => PriceToken::AsRead(NumericReading::Unreadable),
        Some(Spellings::AsRead(number)) => PriceToken::AsRead(parse(number)),
        Some(Spellings::CurrencyGlyph { stripped, .. }) => {
            PriceToken::CurrencyGlyph(parse(stripped))
        }
        Some(Spellings::Ambiguous { number, stripped }) => {
            let as_read = parse(number);
            let without_glyph = parse(stripped);
            if as_read == NumericReading::Unreadable && without_glyph == NumericReading::Unreadable
            {
                PriceToken::AsRead(NumericReading::Unreadable)
            } else {
                PriceToken::Ambiguous {
                    as_read,
                    without_glyph,
                }
            }
        }
    }
}

pub(crate) enum Spellings<'a> {
    AsRead(&'a str),
    CurrencyGlyph {
        stripped: &'a str,
        consumed_digit: bool,
    },
    Ambiguous {
        number: &'a str,
        stripped: &'a str,
    },
}

pub(crate) fn spellings<'a>(
    text: &'a str,
    geometry: Option<&PriceGeometry>,
) -> Option<Spellings<'a>> {
    if text.len() > numeric_reading::MAX_NUMBER_BYTES {
        return None;
    }
    let number = skip_space(number_before_unit(text)?);
    let glyph = |stripped: &'a str, consumed_digit| {
        Some(Spellings::CurrencyGlyph {
            stripped: skip_space(stripped),
            consumed_digit,
        })
    };
    if let Some(stripped) = number.strip_prefix('¤') {
        return glyph(stripped, false);
    }
    let alignment = geometry.filter(|g| !g.currency.is_empty() && !g.first_character.is_empty());
    let inside = alignment.is_some_and(|g| {
        g.first_character.start >= g.currency.start && g.first_character.end <= g.currency.end
    });
    if let Some(stripped) = number.strip_prefix('α') {
        return if inside && skip_space(stripped).starts_with(|c: char| c.is_ascii_digit()) {
            glyph(stripped, false)
        } else {
            None
        };
    }
    let Some(stripped) = number.strip_prefix(CONFUSABLE_PREFIXES) else {
        return Some(Spellings::AsRead(number));
    };
    if inside {
        return glyph(stripped, true);
    }
    if alignment.is_some_and(|g| g.first_character.start >= g.currency.end) {
        return Some(Spellings::AsRead(number));
    }
    Some(Spellings::Ambiguous {
        number,
        stripped: skip_space(stripped),
    })
}

pub(crate) fn needs_alignment(text: &str) -> bool {
    let token = skip_space(text);
    token.starts_with(CONFUSABLE_PREFIXES) || token.starts_with('α')
}

fn skip_space(text: &str) -> &str {
    text.strip_prefix(' ').unwrap_or(text)
}

const CONFUSABLE_PREFIXES: [char; 4] = ['9', '8', '0', '1'];

pub(crate) fn number_before_unit(text: &str) -> Option<&str> {
    text.strip_suffix("/SCU")
        .or_else(|| text.strip_suffix("/5CU"))
        .or_else(|| {
            text.strip_suffix("SCU")
                .filter(|number| numeric_reading::scu_body(number))
        })
}
