// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price-position OCR parsing with explicit evidence for a currency repair.

use std::ops::Range;

use crate::numeric_reading::{self, DecimalPrices, NumericReading};
use tallyline_shared_kernel::api::model::PricePerScu;

/// Half-open horizontal spans in the same rectified text box coordinates.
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
    if text.len() > numeric_reading::MAX_NUMBER_BYTES {
        return PriceToken::AsRead(NumericReading::Unreadable);
    }
    let Some(number) = number_before_unit(text) else {
        return PriceToken::AsRead(NumericReading::Unreadable);
    };
    if let Some(stripped) = number.strip_prefix('¤') {
        return PriceToken::CurrencyGlyph(numeric_reading::price(stripped, decimals));
    }
    let Some(stripped) = number.strip_prefix(['9', '8', '0', '1']) else {
        return PriceToken::AsRead(numeric_reading::price(number, decimals));
    };
    if let Some(PriceGeometry {
        currency,
        first_character,
    }) = geometry
        && !currency.is_empty()
        && !first_character.is_empty()
    {
        if first_character.start >= currency.end {
            return PriceToken::AsRead(numeric_reading::price(number, decimals));
        }
        if first_character.start >= currency.start && first_character.end <= currency.end {
            return PriceToken::CurrencyGlyph(numeric_reading::price(stripped, decimals));
        }
    }
    let as_read = numeric_reading::price(number, decimals);
    let without_glyph = numeric_reading::price(stripped, decimals);
    if as_read == NumericReading::Unreadable && without_glyph == NumericReading::Unreadable {
        return PriceToken::AsRead(NumericReading::Unreadable);
    }
    PriceToken::Ambiguous {
        as_read,
        without_glyph,
    }
}

pub(crate) fn number_before_unit(text: &str) -> Option<&str> {
    text.strip_suffix("/SCU")
        .or_else(|| text.strip_suffix("/5CU"))
        .or_else(|| {
            text.strip_suffix("SCU")
                .filter(|number| numeric_reading::scu_body(number))
        })
}
