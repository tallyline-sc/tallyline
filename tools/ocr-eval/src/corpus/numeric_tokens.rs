// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parser round trips of verified annotations rendered as synthetic tokens.

use std::path::Path;

use serde_json::Value;
use tallyline_recognition::api as recognition_api;
use tallyline_recognition::api::model::{
    DecimalPrices, NumericReading, PriceToken, QuantityBoundary, QuantityLayout, QuantityToken,
};
use tallyline_shared_kernel::api::model::{PricePerScu, ScuQuantity};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_5__verified_complete_card_numbers_survive_synthetic_token_formatting() -> Result<(), String>
{
    let mut checked = 0;
    super::public_entries(Path::new(env!("CARGO_MANIFEST_DIR")), |text| {
        let entry: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if super::field(&entry, "verified") != &Value::Bool(true) {
            return Ok(());
        }
        let captures = super::object(super::field(&entry, "captures"), "captures")?;
        for (name, capture) in captures {
            let cards = super::field(capture, "cards")
                .as_array()
                .ok_or("missing card list")?;
            for card in cards {
                if super::field(card, "partial") == &Value::Bool(true) {
                    continue;
                }
                let price = super::field(card, "pricePerScu");
                let quantity = super::field(card, "scu");
                if price.is_null() || quantity.is_null() {
                    continue;
                }
                check_price(price).map_err(|error| format!("{name}: {error}"))?;
                check_quantity(quantity).map_err(|error| format!("{name}: {error}"))?;
                checked += 1;
            }
        }
        Ok(())
    })?;
    assert!(checked > 0, "no complete verified pairs");
    Ok(())
}

fn grouped(value: &Value) -> Result<String, String> {
    let digits = value
        .as_u64()
        .ok_or_else(|| format!("expected a whole number, got {value}"))?
        .to_string();
    let mut spelling = String::new();
    for (index, ch) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            spelling.push(',');
        }
        spelling.push(ch);
    }
    Ok(spelling)
}

fn check_price(price: &Value) -> Result<(), String> {
    let text = format!("¤{}/SCU", grouped(price)?);
    let expected = price
        .to_string()
        .parse::<PricePerScu>()
        .map_err(|error| error.to_string())?;
    if recognition_api::parse_price_token(&text, DecimalPrices::WholeOnly, None)
        != PriceToken::CurrencyGlyph(literal(expected))
    {
        return Err(format!(
            "price token {text} did not reproduce the reference"
        ));
    }
    Ok(())
}

fn check_quantity(quantity: &Value) -> Result<(), String> {
    let text = format!("{} SCU", grouped(quantity)?);
    let expected = quantity
        .to_string()
        .parse::<ScuQuantity>()
        .map_err(|error| error.to_string())?;
    let token = QuantityToken {
        reading: literal(expected),
        boundary: QuantityBoundary::Intact,
    };
    if recognition_api::parse_quantity_token(&text, QuantityLayout::Isolated) != token {
        return Err(format!(
            "quantity token {text} did not reproduce the reference"
        ));
    }
    Ok(())
}

fn literal<T>(value: T) -> NumericReading<T> {
    NumericReading::Candidates {
        raw: Some(value),
        substituted: None,
        confusable_positions: vec![],
    }
}
