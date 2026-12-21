// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Field assignment and parser round trips for verified annotations on synthetic cards.

use std::path::Path;

use serde_json::Value;
use tallyline_recognition::api as recognition_api;
use tallyline_recognition::api::model::{
    CaptureLayout, CardBorder, CardGeometry, CardNumbers, DecimalPrices, FieldCandidate,
    FieldMatch, GeometryProvenance, ListViewport, NumericBox, NumericProfile, NumericReading,
    PanelGeometry, PanelLimits, PriceToken, QuantityBoundary, QuantityLayout, QuantityToken,
    SuppliedPanels,
};
use tallyline_shared_kernel::api::model::{ImageRaster, PricePerScu, ScuQuantity};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_5__verified_complete_card_numbers_survive_synthetic_token_formatting() -> Result<(), String>
{
    let layout = synthetic_layout()?;
    let profile = NumericProfile::new(0.65, 0.3, 0.6, DecimalPrices::WholeOnly)
        .ok_or("invalid numeric profile")?;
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
                check_pair(&layout, profile, price, quantity)
                    .map_err(|error| format!("{name}: {error}"))?;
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

fn synthetic_layout() -> Result<CaptureLayout, String> {
    let source = ImageRaster::new(120, 120, vec![0xff20_2020; 120 * 120])
        .map_err(|error| format!("{error:?}"))?;
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[40., 10.], [120., 10.], [120., 110.], [40., 110.]],
            output: [80, 100],
        },
        location: PanelGeometry {
            corners: [[0., 10.], [30., 10.], [30., 30.], [0., 30.]],
            output: [30, 20],
        },
        header: [[0., 0.], [120., 0.], [120., 5.], [0., 5.]],
        provenance: GeometryProvenance::Manual,
    };
    let panels = recognition_api::prepare_panels(&source, &supplied, PanelLimits::default())
        .map_err(|error| format!("{error:?}"))?;
    let viewport = ListViewport::new(10., 100., 50).map_err(|error| format!("{error:?}"))?;
    let card = CardGeometry {
        top: CardBorder::Detected([20.; 2]),
        bottom: CardBorder::Detected([80.; 2]),
        name: None,
        price_digits: &[],
    };
    recognition_api::assess_layout(&panels, viewport, &[card]).map_err(|error| format!("{error:?}"))
}

fn observation(text: &str, y: f64) -> NumericBox<'_> {
    NumericBox {
        text,
        corners: [[40., y], [78., y], [78., y + 8.], [40., y + 8.]],
        price_geometry: None,
        quantity_layout: QuantityLayout::Isolated,
    }
}

fn check_pair(
    layout: &CaptureLayout,
    profile: NumericProfile,
    price: &Value,
    quantity: &Value,
) -> Result<(), String> {
    let price_text = format!("¤{}/SCU", grouped(price)?);
    let quantity_text = format!("{} SCU", grouped(quantity)?);
    let lines = [
        observation(&price_text, 42.),
        observation(&quantity_text, 24.),
    ];
    let actual = layout
        .assign_numbers(profile, &lines)
        .map_err(|error| format!("{error:?}"))?;
    let price = price
        .to_string()
        .parse::<PricePerScu>()
        .map_err(|error| error.to_string())?;
    let quantity = quantity
        .to_string()
        .parse::<ScuQuantity>()
        .map_err(|error| error.to_string())?;
    let expected = CardNumbers {
        card_index: 0,
        price: FieldMatch::Single(FieldCandidate {
            line: 0,
            corners: lines[0].corners,
            reading: PriceToken::CurrencyGlyph(literal(price)),
        }),
        quantity: FieldMatch::Single(FieldCandidate {
            line: 1,
            corners: lines[1].corners,
            reading: QuantityToken {
                reading: literal(quantity),
                boundary: QuantityBoundary::Intact,
            },
        }),
    };
    if actual != [expected] {
        return Err(format!(
            "pair {price_text}, {quantity_text} did not reproduce the reference"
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
