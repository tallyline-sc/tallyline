// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quantity-position OCR parsing anchored to the printed SCU unit.

use crate::numeric_reading::{self, NumericReading};
use tallyline_shared_kernel::api::model::ScuQuantity;

/// Layout evidence for one quantity token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityLayout<'a> {
    /// The box contains the quantity independently of its commodity name.
    Isolated,
    /// Exact text belonging to an independently matched commodity name.
    Glued {
        /// Matched name fragment before the number.
        name_prefix: &'a str,
        /// Matched name fragment after the unit, possibly empty.
        name_suffix: &'a str,
    },
}

/// Evidence for the start of the numeric span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityBoundary {
    /// No neighbouring numeric group was excluded.
    Intact,
    /// An adjacent group was excluded and the result needs review.
    ExcludedLeadingGroup,
}

/// Quantity hypotheses with positions relative to the numeric span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantityToken {
    /// The numeric result before scoring or confirmation.
    pub reading: NumericReading<ScuQuantity>,
    /// Whether a neighbouring group was excluded.
    pub boundary: QuantityBoundary,
}

/// Parses a single quantity box with its printed unit.
#[must_use]
pub fn parse_quantity_token(text: &str, layout: QuantityLayout<'_>) -> QuantityToken {
    let Some(body) = (text.len() <= numeric_reading::MAX_NUMBER_BYTES)
        .then(|| number_before_unit(text, layout))
        .flatten()
    else {
        return QuantityToken {
            reading: NumericReading::Unreadable,
            boundary: QuantityBoundary::Intact,
        };
    };
    let (number, boundary) = quantity_span(body);
    let reading = if layout == QuantityLayout::Isolated && matches!(text, "OSCU" | "O SCU") {
        numeric_reading::quantity("O")
    } else {
        read_number(number)
    };
    QuantityToken { reading, boundary }
}

pub(crate) fn number_before_unit<'a>(text: &'a str, layout: QuantityLayout<'_>) -> Option<&'a str> {
    if text.contains(['¤', '/']) {
        return None;
    }
    let field = match layout {
        QuantityLayout::Isolated => text,
        QuantityLayout::Glued {
            name_prefix,
            name_suffix,
        } => {
            if name_prefix.len() > text.len()
                || name_suffix.len() > text.len()
                || name_prefix.trim().is_empty()
                || !name_prefix
                    .chars()
                    .chain(name_suffix.chars())
                    .all(|ch| ch.is_alphabetic() || ch == ' ')
            {
                return None;
            }
            text.strip_prefix(name_prefix)?.strip_suffix(name_suffix)?
        }
    };
    field
        .strip_suffix("SCU")
        .or_else(|| field.strip_suffix("5CU"))
        .or_else(|| field.strip_suffix("SCLI"))
        .filter(|number| numeric_reading::scu_body(number))
}

fn quantity_span(body: &str) -> (&str, QuantityBoundary) {
    let labelled = body.strip_prefix("SIZE ");
    let field = labelled.unwrap_or(body);
    if let Some((group, rest)) = field.split_once(' ')
        && !group.is_empty()
        && group.bytes().all(|byte| byte.is_ascii_digit())
        && rest.starts_with(|ch: char| ch.is_ascii_digit())
        && (labelled.is_some() || !starts_with_thousands(rest))
    {
        return (rest, QuantityBoundary::ExcludedLeadingGroup);
    }
    (body, QuantityBoundary::Intact)
}

fn starts_with_thousands(rest: &str) -> bool {
    let digits = rest
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || numeric_reading::confusable_digit(*ch).is_some())
        .count();
    digits == 3 || uncertain_tail(rest).is_some_and(|(prefix, _)| matches!(prefix.len(), 2 | 3))
}

fn uncertain_tail(body: &str) -> Option<(&str, char)> {
    let (index, last) = body.char_indices().next_back()?;
    let digit = match last {
        'i' => '1',
        _ => numeric_reading::confusable_digit(last)?,
    };
    let prefix = body.get(..index)?;
    prefix
        .ends_with(|ch: char| ch.is_ascii_digit())
        .then_some((prefix, digit))
}

fn literal_quantity(text: &str) -> Option<ScuQuantity> {
    match numeric_reading::quantity(text) {
        NumericReading::Candidates { raw, .. } => raw,
        NumericReading::Unreadable | NumericReading::Inconsistent => None,
    }
}

fn read_number(body: &str) -> NumericReading<ScuQuantity> {
    let number = body.strip_suffix(' ').unwrap_or(body);
    if number.ends_with(['K', 'M']) || number.ends_with(|ch: char| ch.is_ascii_digit()) {
        return numeric_reading::quantity(number);
    }
    let Some((prefix, digit)) = uncertain_tail(body) else {
        return NumericReading::Unreadable;
    };
    let raw = literal_quantity(prefix);
    let substituted = literal_quantity(&format!("{prefix}{digit}"));
    if raw.is_none() && substituted.is_none() {
        return NumericReading::Unreadable;
    }
    NumericReading::Candidates {
        raw,
        substituted,
        confusable_positions: vec![prefix.chars().count()],
    }
}
