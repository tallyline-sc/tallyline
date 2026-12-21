// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price-position OCR observations with independent horizontal alignment.

use tallyline_recognition::api as recognition_api;
use tallyline_recognition::api::model::{DecimalPrices, NumericReading, PriceGeometry, PriceToken};
use tallyline_shared_kernel::api::model::PricePerScu;

fn read(text: &str, geometry: Option<&PriceGeometry>) -> PriceToken {
    recognition_api::parse_price_token(text, DecimalPrices::WholeOnly, geometry)
}

fn literal(text: &str) -> Result<NumericReading<PricePerScu>, Box<dyn std::error::Error>> {
    Ok(NumericReading::Candidates {
        raw: Some(text.parse()?),
        substituted: None,
        confusable_positions: vec![],
    })
}

#[test]
fn r_ocr_5__strip_a_leading_digit_only_when_its_frames_identify_the_glyph()
-> Result<(), Box<dyn std::error::Error>> {
    let right = PriceGeometry {
        currency: 2..12,
        first_character: 12..20,
    };
    let inside = PriceGeometry {
        currency: 2..12,
        first_character: 2..12,
    };
    for (token, value) in [("8,328", "8328"), ("8,671", "8671"), ("8,585", "8585")] {
        assert_eq!(
            read(&format!("{token}/SCU"), Some(&right)),
            PriceToken::AsRead(literal(value)?)
        );
        for prefix in ['9', '8', '0', '1'] {
            let text = format!("{prefix}{token}/SCU");
            assert_eq!(
                read(&text, Some(&inside)),
                PriceToken::CurrencyGlyph(literal(value)?)
            );
            for span in [None, Some(11..14), Some(0..2), Some(5..5)] {
                let geometry = span.map(|first_character| PriceGeometry {
                    currency: 2..12,
                    first_character,
                });
                assert_eq!(
                    read(&text, geometry.as_ref()),
                    PriceToken::Ambiguous {
                        as_read: literal(&format!("{prefix}{value}"))?,
                        without_glyph: literal(value)?,
                    }
                );
            }
        }
    }
    Ok(())
}

#[test]
fn r_ocr_5__price_position_requires_a_supported_unit_and_keeps_substitutions_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    for (text, value) in [
        ("¤1.5K/5CU", "1500"),
        ("¤ 1,000/SCU", "1000"),
        ("¤1.25M/SCU", "1250000"),
        ("¤9,007,199,254,740,993/SCU", "9007199254740993"),
    ] {
        assert_eq!(read(text, None), PriceToken::CurrencyGlyph(literal(value)?));
    }
    assert_eq!(read("3,237SCU", None), PriceToken::AsRead(literal("3237")?));
    assert_eq!(
        read("96705/SCU", None),
        PriceToken::Ambiguous {
            as_read: literal("96705")?,
            without_glyph: literal("6705")?
        }
    );
    let witnessed = PriceGeometry {
        currency: 0..10,
        first_character: 1..8,
    };
    for token in ["8 1,000/SCU", "α 1,000/SCU", "α1,000/SCU"] {
        assert_eq!(
            read(token, Some(&witnessed)),
            PriceToken::CurrencyGlyph(literal("1000")?)
        );
    }
    assert_eq!(read(" 1,000/SCU", None), read("1,000/SCU", None));
    assert_eq!(
        read(" 2,000/SCU", None),
        PriceToken::AsRead(literal("2000")?)
    );
    for token in ["α1,000/SCU", "α 1,000/SCU", "α  1,000/SCU", "α 1,000/SCU "] {
        assert_eq!(
            read(token, None),
            PriceToken::AsRead(NumericReading::Unreadable)
        );
    }
    for token in ["$1,000/SCU", "α  1,000/SCU", "-1,000/SCU", "α-1,000/SCU"] {
        assert_eq!(
            read(token, Some(&witnessed)),
            PriceToken::AsRead(NumericReading::Unreadable)
        );
    }
    assert_eq!(
        read("B,585/SCU", Some(&witnessed)),
        PriceToken::AsRead(NumericReading::Candidates {
            raw: None,
            substituted: Some("8585".parse()?),
            confusable_positions: vec![0],
        })
    );
    assert_eq!(
        read("¤1,50/SCU", None),
        PriceToken::CurrencyGlyph(NumericReading::Inconsistent)
    );
    assert_eq!(
        recognition_api::parse_price_token("¤1,50/SCU", DecimalPrices::Allowed, None),
        PriceToken::CurrencyGlyph(literal("1.5")?)
    );
    for text in [
        "¤333",
        "7",
        "$333/SCU",
        "X1/SCU",
        "-33/SCU",
        "+3/SCU",
        "?/SCU",
        "333/SCLI",
        "333cSCU",
        "333µSCU",
        "333/SCU/SCU",
        "1?7/SCU",
        "9+/SCU",
        "8$111/SCU",
        "1,23,456/SCU",
        "333/SCU\n",
        "333//SCU",
    ] {
        assert_eq!(
            read(text, None),
            PriceToken::AsRead(NumericReading::Unreadable),
            "{text}"
        );
    }
    let long = format!("¤{}7/SCU", "0".repeat(126));
    assert_eq!(
        read(&long, None),
        PriceToken::AsRead(NumericReading::Unreadable)
    );
    Ok(())
}

#[test]
fn r_ocr_5__uncertain_alignment_keeps_both_spellings_exact()
-> Result<(), proptest::test_runner::TestError<(u32, char)>> {
    let prefixes = proptest::sample::select(vec!['0', '1', '8', '9']);
    super::support::property_runner().run(&(0_u32..=u32::MAX, prefixes), |(value, prefix)| {
        let text = format!("{prefix}{value}/SCU");
        let PriceToken::Ambiguous {
            as_read,
            without_glyph,
        } = read(&text, None)
        else {
            return Err(proptest::test_runner::TestCaseError::fail(
                "missing ambiguous prefix",
            ));
        };
        let with_prefix = format!("{prefix}{value}");
        let expected = literal(&with_prefix)
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let original = literal(&value.to_string())
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        proptest::prop_assert_eq!(as_read, expected);
        proptest::prop_assert_eq!(without_glyph, original);
        Ok(())
    })
}

#[test]
fn r_ocr_5__grouping_and_decimal_markers_must_be_consistent()
-> Result<(), Box<dyn std::error::Error>> {
    let parse = |text| recognition_api::parse_price_token(text, DecimalPrices::Allowed, None);
    for text in [
        "¤1,234.50/SCU",
        "¤1.234,50/SCU",
        "¤1 234,50/SCU",
        "¤1234,5/SCU",
    ] {
        assert_eq!(
            parse(text),
            PriceToken::CurrencyGlyph(literal("1234.5")?),
            "{text}"
        );
    }
    for text in [
        "¤1,234,50/SCU",
        "¤1.234.5/SCU",
        "¤1,234.567/SCU",
        "¤1 234 5/SCU",
        "¤1 5K/SCU",
    ] {
        assert_eq!(
            parse(text),
            PriceToken::CurrencyGlyph(NumericReading::Unreadable),
            "{text}"
        );
    }
    Ok(())
}
