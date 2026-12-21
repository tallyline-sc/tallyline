// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact numeric evidence for one shop card without the detector's transcription.

use crate::api::StorageError;
use crate::ocr_corners::Corners;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::str::FromStr;
use tallyline_shared_kernel::api::model::{PricePerScu, ScuQuantity};
use tallyline_workflows::api::model::{
    CardNumbers, FieldCandidate, FieldMatch, NumericReading, PanelLimits, PriceToken,
    QuantityBoundary, QuantityToken, ShopRegion,
};

const MAX_CARDS: usize = 128;
const MAX_LINES: usize = 1_000;
const MAX_TOKEN_BYTES: usize = 128;
const MAX_NUMERIC_CHARACTERS: usize = MAX_TOKEN_BYTES - "SCU".len();
const MAX_PRICE_DECIMALS: usize = 2;

/// Ordered price and quantity hypotheses for a single layout candidate.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Numbers {
    card_index: usize,
    price: Field<Price>,
    quantity: Field<Quantity>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Field<T> {
    Missing,
    Single(Candidate<T>),
    Ambiguous(Vec<Candidate<T>>),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Candidate<T> {
    line: usize,
    corners: Corners,
    reading: T,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Price {
    AsRead(Reading),
    CurrencyGlyph(Reading),
    Ambiguous {
        as_read: Reading,
        without_glyph: Reading,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Quantity {
    reading: Reading,
    boundary: Boundary,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Boundary {
    Intact,
    ExcludedLeadingGroup,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Reading {
    Unreadable,
    Inconsistent,
    Candidates {
        #[serde(deserialize_with = "Option::deserialize")]
        raw: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        substituted: Option<String>,
        confusable_positions: Vec<usize>,
    },
}

/// Preserves every competing observation and the exact coordinates of its source.
#[must_use]
pub(crate) fn encode(value: &CardNumbers) -> Numbers {
    Numbers {
        card_index: value.card_index,
        price: encode_field(&value.price, encode_price),
        quantity: encode_field(&value.quantity, |token| Quantity {
            reading: encode_reading(&token.reading),
            boundary: match token.boundary {
                QuantityBoundary::Intact => Boundary::Intact,
                QuantityBoundary::ExcludedLeadingGroup => Boundary::ExcludedLeadingGroup,
            },
        }),
    }
}

fn encode_field<T, U>(field: &FieldMatch<T>, map: impl Fn(&T) -> U) -> Field<U> {
    let candidate = |value: &FieldCandidate<T>| Candidate {
        line: value.line,
        corners: value.corners.into(),
        reading: map(&value.reading),
    };
    match field {
        FieldMatch::Missing => Field::Missing,
        FieldMatch::Single(value) => Field::Single(candidate(value)),
        FieldMatch::Ambiguous(values) => Field::Ambiguous(values.iter().map(candidate).collect()),
    }
}

fn encode_price(value: &PriceToken) -> Price {
    match value {
        PriceToken::AsRead(reading) => Price::AsRead(encode_reading(reading)),
        PriceToken::CurrencyGlyph(reading) => Price::CurrencyGlyph(encode_reading(reading)),
        PriceToken::Ambiguous {
            as_read,
            without_glyph,
        } => Price::Ambiguous {
            as_read: encode_reading(as_read),
            without_glyph: encode_reading(without_glyph),
        },
    }
}

fn encode_reading<T: Display>(value: &NumericReading<T>) -> Reading {
    match value {
        NumericReading::Unreadable => Reading::Unreadable,
        NumericReading::Inconsistent => Reading::Inconsistent,
        NumericReading::Candidates {
            raw,
            substituted,
            confusable_positions,
        } => Reading::Candidates {
            raw: raw.as_ref().map(ToString::to_string),
            substituted: substituted.as_ref().map(ToString::to_string),
            confusable_positions: confusable_positions.clone(),
        },
    }
}

/// Restores numeric observations in the coordinate system of the masked shop panel.
///
/// # Errors
/// Rejects invalid ordinals, repeated lines, invalid geometry or inconsistent numeric evidence.
pub(crate) fn decode(value: Numbers, dimensions: [u32; 2]) -> Result<CardNumbers, StorageError> {
    let [width, height] = dimensions;
    let limits = PanelLimits::default();
    if value.card_index >= MAX_CARDS
        || dimensions.contains(&0)
        || width.max(height) > limits.max_side()
        || u64::from(width) * u64::from(height) > limits.max_total_pixels()
    {
        return Err(StorageError::InvalidCache);
    }
    let mut seen = [false; MAX_LINES];
    Ok(CardNumbers {
        card_index: value.card_index,
        price: decode_field(value.price, dimensions, &mut seen, decode_price)?,
        quantity: decode_field(value.quantity, dimensions, &mut seen, decode_quantity)?,
    })
}

fn decode_field<T, U>(
    field: Field<T>,
    dimensions: [u32; 2],
    seen: &mut [bool],
    map: impl Fn(T) -> Result<U, StorageError>,
) -> Result<FieldMatch<U>, StorageError> {
    let mut previous = None;
    let mut restore = |value: Candidate<T>| {
        let used = seen.get_mut(value.line).ok_or(StorageError::InvalidCache)?;
        if *used || previous.is_some_and(|line| line >= value.line) {
            return Err(StorageError::InvalidCache);
        }
        *used = true;
        previous = Some(value.line);
        let corners = value.corners.points();
        ShopRegion::new(corners, None, dimensions).ok_or(StorageError::InvalidCache)?;
        Ok(FieldCandidate {
            line: value.line,
            corners,
            reading: map(value.reading)?,
        })
    };
    match field {
        Field::Missing => Ok(FieldMatch::Missing),
        Field::Single(candidate) => Ok(FieldMatch::Single(restore(candidate)?)),
        Field::Ambiguous(values) => {
            if !(2..=MAX_LINES).contains(&values.len()) {
                return Err(StorageError::InvalidCache);
            }
            let candidates = values.into_iter().map(restore).collect::<Result<_, _>>()?;
            Ok(FieldMatch::Ambiguous(candidates))
        }
    }
}

fn decode_price(value: Price) -> Result<PriceToken, StorageError> {
    let read = |reading| decode_reading::<PricePerScu>(reading, Unit::Price);
    match value {
        Price::AsRead(reading) => Ok(PriceToken::AsRead(read(reading)?)),
        Price::CurrencyGlyph(reading) => Ok(PriceToken::CurrencyGlyph(read(reading)?)),
        Price::Ambiguous {
            as_read,
            without_glyph,
        } => {
            if matches!(
                (&as_read, &without_glyph),
                (Reading::Unreadable, Reading::Unreadable)
            ) {
                return Err(StorageError::InvalidCache);
            }
            Ok(PriceToken::Ambiguous {
                as_read: read(as_read)?,
                without_glyph: read(without_glyph)?,
            })
        }
    }
}

fn decode_quantity(value: Quantity) -> Result<QuantityToken, StorageError> {
    Ok(QuantityToken {
        reading: decode_reading::<ScuQuantity>(value.reading, Unit::Quantity)?,
        boundary: match value.boundary {
            Boundary::Intact => QuantityBoundary::Intact,
            Boundary::ExcludedLeadingGroup => QuantityBoundary::ExcludedLeadingGroup,
        },
    })
}

#[derive(Clone, Copy)]
enum Unit {
    Price,
    Quantity,
}

fn decode_reading<T: Display + FromStr>(
    value: Reading,
    unit: Unit,
) -> Result<NumericReading<T>, StorageError> {
    match value {
        Reading::Unreadable => Ok(NumericReading::Unreadable),
        Reading::Inconsistent => match unit {
            Unit::Price => Ok(NumericReading::Inconsistent),
            Unit::Quantity => Err(StorageError::InvalidCache),
        },
        Reading::Candidates {
            raw,
            substituted,
            confusable_positions,
        } => {
            let positions = &confusable_positions;
            let valid = match (raw.is_some(), substituted.is_some()) {
                (false, false) => false,
                (false, true) => !positions.is_empty(),
                (true, has_alternative) => match unit {
                    Unit::Price => !has_alternative && positions.is_empty(),
                    Unit::Quantity => match positions.as_slice() {
                        [] => !has_alternative,
                        [tail] => *tail > 0,
                        _ => false,
                    },
                },
            };
            if !valid
                || !positions.is_sorted_by(|left, right| left < right)
                || positions
                    .last()
                    .is_some_and(|&index| index >= MAX_NUMERIC_CHARACTERS)
            {
                return Err(StorageError::InvalidCache);
            }
            let parse = |text: &str| canonical(text, unit);
            Ok(NumericReading::Candidates {
                raw: raw.as_deref().map(parse).transpose()?,
                substituted: substituted.as_deref().map(parse).transpose()?,
                confusable_positions,
            })
        }
    }
}

fn canonical<T: Display + FromStr>(text: &str, unit: Unit) -> Result<T, StorageError> {
    let precision = match unit {
        Unit::Price => MAX_PRICE_DECIMALS,
        Unit::Quantity => 0,
    };
    if text.len() > MAX_TOKEN_BYTES
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        || text
            .split_once('.')
            .is_some_and(|(_, digits)| digits.len() > precision)
    {
        return Err(StorageError::InvalidCache);
    }
    let value = text.parse::<T>().map_err(|_| StorageError::InvalidCache)?;
    if value.to_string() != text {
        return Err(StorageError::InvalidCache);
    }
    Ok(value)
}
