// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quantity-position OCR observations with explicit name boundaries.

use tallyline_recognition::api as recognition_api;
use tallyline_recognition::api::model::{
    NumericReading, QuantityBoundary, QuantityLayout, QuantityToken,
};
use tallyline_shared_kernel::api::model::ScuQuantity;

fn literal(value: u32) -> NumericReading<ScuQuantity> {
    NumericReading::Candidates {
        raw: Some(ScuQuantity::whole(value)),
        substituted: None,
        confusable_positions: vec![],
    }
}

fn read(text: &str) -> QuantityToken {
    recognition_api::parse_quantity_token(text, QuantityLayout::Isolated)
}

#[test]
fn r_ocr_5__only_a_complete_scu_anchor_allows_a_quantity() {
    for (text, value) in [
        ("333 SCU", 333),
        ("333K SCU", 333000),
        ("0 SCU", 0),
        ("12,000 SCU", 12000),
        ("12 000SCU", 12000),
        ("12.000SCLI", 12000),
        ("125CU", 12),
        ("12 5CU", 12),
    ] {
        assert_eq!(read(text).reading, literal(value), "{text}");
    }
    let long = format!("{}7 SCU", "0".repeat(126));
    assert_eq!(read(&long).reading, NumericReading::Unreadable);
    for text in [
        "250 cSCU",
        "250 CSCU",
        "250cSCU",
        "250 µSCU",
        "250μSCU",
        "250c5CU",
        "250µSCLI",
        "250mSCU",
        "250XSCU",
        "250 XS",
        "250?",
        "250",
        "250/",
        "1.5K SCU",
        "1.50 SCU",
        "3,237/SCU",
        "3,237/5CU",
        "¤250SCU",
        "250SCUite",
        "250SCU SCU",
        "SCU",
        "SIZE 1",
        "250c SCU",
        "12,34,567 SCU",
        "-1 SCU",
        "1e2SCU",
        "250 SCU\n",
        "25?SCU",
    ] {
        assert_eq!(read(text).reading, NumericReading::Unreadable, "{text}");
    }
}

#[test]
fn r_ocr_5__name_letters_do_not_become_quantity_digits() {
    for (text, prefix) in [("Compos0iSCU", "Compos"), ("COMPOS0ISCU", "COMPOS")] {
        assert_eq!(
            recognition_api::parse_quantity_token(
                text,
                QuantityLayout::Glued {
                    name_prefix: prefix,
                    name_suffix: ""
                }
            )
            .reading,
            ambiguous_one()
        );
        assert_eq!(read(text).reading, NumericReading::Unreadable);
    }
    for text in ["0lSCU", "0|SCU", "0iSCU", "0ISCU"] {
        assert_eq!(read(text).reading, ambiguous_one());
    }
    assert_eq!(
        read("7BSCU").reading,
        NumericReading::Candidates {
            raw: Some(ScuQuantity::whole(7)),
            substituted: Some(ScuQuantity::whole(78)),
            confusable_positions: vec![1],
        }
    );
    for text in ["0ilSCU", "0IISCU", "0l SCU", "0lµSCU", "iSCU", "0iiSCU"] {
        assert_eq!(read(text).reading, NumericReading::Unreadable, "{text}");
    }
    let name = QuantityLayout::Glued {
        name_prefix: "Compos",
        name_suffix: "ite",
    };
    assert_eq!(
        recognition_api::parse_quantity_token("Compos0 SCUite", name).reading,
        literal(0)
    );
    for text in [
        "Compos0 SCU",
        "Compos5 cSCUite",
        "Compos0 SCUite?",
        "Compo0 SCUite",
    ] {
        assert_eq!(
            recognition_api::parse_quantity_token(text, name).reading,
            NumericReading::Unreadable
        );
    }
}

#[test]
fn r_ocr_5__isolated_letter_o_offers_zero_only_for_review() {
    for text in ["O SCU", "OSCU"] {
        assert_eq!(
            read(text),
            QuantityToken {
                reading: NumericReading::Candidates {
                    raw: None,
                    substituted: Some(ScuQuantity::whole(0)),
                    confusable_positions: vec![0],
                },
                boundary: QuantityBoundary::Intact,
            },
            "{text}"
        );
    }
    for text in [
        "O  SCU", "O5CU", "O SCLI", "O cSCU", "O/SCU", "O", "D SCU", "o SCU",
    ] {
        assert_eq!(read(text).reading, NumericReading::Unreadable, "{text}");
    }
    let glued = QuantityLayout::Glued {
        name_prefix: "Iron",
        name_suffix: "",
    };
    assert_eq!(
        recognition_api::parse_quantity_token("IronO SCU", glued).reading,
        NumericReading::Unreadable
    );
}

fn ambiguous_one() -> NumericReading<ScuQuantity> {
    NumericReading::Candidates {
        raw: Some(ScuQuantity::whole(0)),
        substituted: Some(ScuQuantity::whole(1)),
        confusable_positions: vec![1],
    }
}

#[test]
fn r_ocr_5__an_adjacent_size_never_extends_a_quantity() {
    for (text, expected) in [
        ("SIZE 1 12,000 SCU", 12000),
        ("1 12,000 SCU", 12000),
        ("SIZE 1 12 000 SCU", 12000),
        ("SIZE 1 333 SCU", 333),
        ("1 12000 SCU", 12000),
    ] {
        assert_eq!(
            read(text),
            QuantityToken {
                reading: literal(expected),
                boundary: QuantityBoundary::ExcludedLeadingGroup
            },
            "{text}"
        );
    }
    for text in ["12 000 SCU", "12,000 SCU"] {
        assert_eq!(
            read(text),
            QuantityToken {
                reading: literal(12000),
                boundary: QuantityBoundary::Intact
            }
        );
    }
    for text in [
        "250 c 12 SCU",
        "1? 12,000 SCU",
        "SIZE 1 SCU",
        "4  55 SCU",
        "4 -55 SCU",
    ] {
        assert_eq!(read(text).reading, NumericReading::Unreadable, "{text}");
    }
}

#[test]
fn r_ocr_5__group_width_counts_confusable_positions_before_excluding_neighbours() {
    assert_eq!(
        read("12 0O0 SCU"),
        QuantityToken {
            reading: NumericReading::Candidates {
                raw: None,
                substituted: Some(ScuQuantity::whole(12000)),
                confusable_positions: vec![4],
            },
            boundary: QuantityBoundary::Intact,
        }
    );
}

#[test]
fn r_ocr_5__subunits_and_unknown_units_never_yield_scu()
-> Result<(), proptest::test_runner::TestError<(u32, &'static str)>> {
    let unsupported = proptest::sample::select(vec!["µ", "μ", "c", "m", "?", "/", "X", "¤"]);
    super::support::property_runner().run(&(0_u32..=u32::MAX, unsupported), |(value, prefix)| {
        for unit in ["SCU", "5CU", "SCLI"] {
            for gap in ["", " "] {
                let text = format!("{value}{gap}{prefix}{unit}");
                proptest::prop_assert_eq!(read(&text).reading, NumericReading::Unreadable);
            }
        }
        Ok(())
    })
}

#[test]
fn r_ocr_5__an_uncertain_final_letter_cannot_change_a_valid_group_boundary() {
    for text in ["1 000ISCU", "1 000iSCU", "1,000lSCU"] {
        assert_eq!(
            read(text),
            QuantityToken {
                reading: NumericReading::Candidates {
                    raw: Some(ScuQuantity::whole(1000)),
                    substituted: None,
                    confusable_positions: vec![5],
                },
                boundary: QuantityBoundary::Intact,
            },
            "{text}"
        );
    }
    for text in ["1 00ISCU", "1 00iSCU", "1,00lSCU"] {
        assert_eq!(
            read(text),
            QuantityToken {
                reading: NumericReading::Candidates {
                    raw: None,
                    substituted: Some(ScuQuantity::whole(1001)),
                    confusable_positions: vec![4],
                },
                boundary: QuantityBoundary::Intact,
            },
            "{text}"
        );
    }
}

#[test]
fn r_ocr_5__a_matched_multiword_name_can_surround_the_quantity() {
    let name = QuantityLayout::Glued {
        name_prefix: "Recycled Material Compos",
        name_suffix: "ite",
    };
    assert_eq!(
        recognition_api::parse_quantity_token("Recycled Material Compos0 SCUite", name).reading,
        literal(0)
    );
}
