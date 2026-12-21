// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assignment of numeric observations to one complete card and field.

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CardBorder, DecimalPrices, FieldCandidate, FieldMatch, LayoutRefusal, ListViewport, NumericBox,
    NumericProfile, PriceGeometry, QuantityLayout,
};

fn reading(text: &str, y: f64) -> NumericBox<'_> {
    NumericBox {
        text,
        corners: [[102., y], [154., y], [154., y + 6.], [102., y + 6.]],
        price_geometry: None,
        quantity_layout: QuantityLayout::Isolated,
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_5__plain_scu_is_a_price_only_in_the_price_band_of_a_complete_card() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [
        super::card(104., 164.),
        super::card(170., 230.),
        super::card(40., 100.),
    ];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let boxes = [
        reading("3,237SCU", 126.),
        reading("333 SCU", 46.),
        reading("77 SCU", 176.),
    ];
    let fields = layout.assign_numbers(profile, &boxes).unwrap();
    assert_eq!(fields.len(), 2);
    let [first, second] = [&fields[0], &fields[1]];
    assert_eq!(first.card_index, 2);
    assert_eq!(
        first.quantity,
        FieldMatch::Single(FieldCandidate {
            line: 1,
            corners: boxes[1].corners,
            reading: api::parse_quantity_token("333 SCU", QuantityLayout::Isolated),
        })
    );
    assert_eq!(first.price, FieldMatch::Missing);
    assert_eq!(second.card_index, 0);
    assert_eq!(second.quantity, FieldMatch::Missing);
    assert_eq!(
        second.price,
        FieldMatch::Single(FieldCandidate {
            line: 0,
            corners: boxes[0].corners,
            reading: api::parse_price_token("3,237SCU", DecimalPrices::WholeOnly, None),
        })
    );
}

#[test]
fn suffixes_and_currency_evidence_never_switch_fields() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(40., 100.)]).unwrap();
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let glyph = PriceGeometry {
        currency: 0..5,
        first_character: 1..4,
    };
    for text in [
        "250",
        "250/SCU",
        "250/5CU",
        "¤250SCU",
        "250cSCU",
        "250µSCU",
        "250μ5CU",
        "250cSCLI",
        "250SCUite",
    ] {
        let fields = layout
            .assign_numbers(profile, &[reading(text, 46.)])
            .unwrap();
        assert_eq!(fields[0].quantity, FieldMatch::Missing, "{text}");
        assert_eq!(fields[0].price, FieldMatch::Missing, "{text}");
    }
    for text in ["250", "2505CU", "250SCLI", "250cSCU", "250µSCU"] {
        let fields = layout
            .assign_numbers(profile, &[reading(text, 62.)])
            .unwrap();
        assert_eq!(fields[0].price, FieldMatch::Missing, "{text}");
        assert_eq!(fields[0].quantity, FieldMatch::Missing, "{text}");
    }
    let lines = [
        NumericBox {
            price_geometry: Some(&glyph),
            ..reading("9250SCU", 46.)
        },
        NumericBox {
            price_geometry: Some(&glyph),
            ..reading("98,585/5CU", 62.)
        },
    ];
    let fields = layout.assign_numbers(profile, &lines).unwrap();
    assert_eq!(fields[0].quantity, FieldMatch::Missing);
    assert_eq!(
        fields[0].price,
        FieldMatch::Single(FieldCandidate {
            line: 1,
            corners: lines[1].corners,
            reading: api::parse_price_token("98,585/5CU", DecimalPrices::WholeOnly, Some(&glyph)),
        })
    );
}

#[test]
fn ambiguous_card_extents_block_assignment_even_for_partial_candidates() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let mut first = super::card(40., 100.);
    first.bottom = CardBorder::Detected([90., 110.]);
    for top in [
        CardBorder::Detected([105.; 2]),
        CardBorder::Estimated([105.; 2]),
    ] {
        let mut next = super::card(105., 165.);
        next.top = top;
        let layout = api::assess_layout(&panels, viewport, &[next, first.clone()]).unwrap();
        assert_eq!(
            layout.assign_numbers(profile, &[reading("333 SCU", 106.)]),
            Err(LayoutRefusal::Card),
        );
    }
    let layout = api::assess_layout(&panels, viewport, &[first, super::card(110., 170.)]).unwrap();
    let fields = layout
        .assign_numbers(profile, &[reading("333 SCU", 110.), reading("3/SCU", 132.)])
        .unwrap();
    assert_eq!(fields[1].quantity, FieldMatch::Missing);
    assert!(matches!(
        fields[1].price,
        FieldMatch::Single(FieldCandidate { line: 1, .. })
    ));
}

#[test]
fn one_invalid_observation_refuses_the_whole_bounded_assignment() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(40., 100.)]).unwrap();
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let good = reading("333 SCU", 46.);
    for corners in [
        [[-1., 62.], [150., 62.], [150., 70.], [110., 70.]],
        [[110., 62.], [161., 62.], [150., 70.], [110., 70.]],
        [[110., 62.], [150., 62.], [150., 201.], [110., 70.]],
        [[110., 62.], [150., 62.], [150., f64::NAN], [110., 70.]],
        [[110., 62.], [150., 62.], [120., 64.], [110., 70.]],
        [[150., 70.], [110., 70.], [110., 62.], [150., 62.]],
    ] {
        let invalid = NumericBox {
            corners,
            ..reading("2/SCU", 62.)
        };
        assert_eq!(
            layout.assign_numbers(profile, &[good, invalid]),
            Err(LayoutRefusal::Field)
        );
    }
    assert!(layout.assign_numbers(profile, &vec![good; 1_000]).is_ok());
    assert_eq!(
        layout.assign_numbers(profile, &vec![good; 1_001]),
        Err(LayoutRefusal::FieldLimit)
    );
    let longest = "\u{00fc}".repeat(2_048);
    assert!(
        layout
            .assign_numbers(profile, &[reading(&longest, 62.)])
            .is_ok()
    );
    let over = format!("{longest}1");
    assert_eq!(
        layout.assign_numbers(profile, &[good, reading(&over, 62.)]),
        Err(LayoutRefusal::FieldLimit)
    );
}

#[test]
fn a_label_and_a_separate_price_can_locate_stock_across_the_usual_divider() {
    let panels = super::panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout =
        api::assess_layout(&panels, viewport, &[super::card(40., 100.)]).expect("full card");
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).expect("bands");
    let heading = reading("SHOP QUANTITY", 45.);
    let stock = reading("2,100 SCU", 55.);
    let price = reading("2,990/SCU", 64.);
    let left = NumericBox {
        corners: [[15., 45.], [65., 45.], [65., 51.], [15., 51.]],
        ..heading
    };
    for boxes in [
        [heading, stock, price],
        [price, stock, heading],
        [stock, price, heading],
    ] {
        let fields = layout
            .assign_numbers(profile, &boxes)
            .expect("bounded layout");
        assert_eq!(
            fields[0]
                .literal_quantity()
                .expect("labelled stock")
                .to_string(),
            "2100"
        );
        assert_eq!(
            fields[0].literal_price().expect("price").to_string(),
            "2990"
        );
    }
    for boxes in [
        &[stock, price][..],
        &[heading, stock],
        &[heading, stock, reading("2,990 SCU", 64.)],
        &[heading, stock, reading("2,990/SCU", 61.)],
        &[left, stock, price],
        &[reading("SHOP QUANTITY", 50.), stock, price],
        &[heading, stock, price, heading],
        &[heading, stock, price, price],
        &[heading, stock, price, stock],
        &[heading, stock, price, reading("500 SCU", 47.)],
        &[heading, stock, price, reading("500 SCU", 47.), stock],
        &[heading, reading("2100/SCU", 55.), price],
        &[heading, reading("2100 SCU", 52.), price],
        &[heading, reading("2100 SCU", 58.), price],
    ] {
        let fields = layout
            .assign_numbers(profile, boxes)
            .expect("bounded layout");
        assert!(fields[0].literal_quantity().is_err());
    }
}

#[test]
fn competing_observations_cannot_be_resolved_by_their_spelling_or_input_order() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(40., 100.)]).unwrap();
    let profile = NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let glued = QuantityLayout::Glued {
        name_prefix: "Compos",
        name_suffix: "ite",
    };
    let quantity = NumericBox {
        quantity_layout: glued,
        ..reading("Compos0 SCUite", 46.)
    };
    let price = reading("?/SCU", 62.);
    let fields = layout.assign_numbers(profile, &[quantity, price]).unwrap();
    assert_eq!(
        fields[0].quantity,
        FieldMatch::Single(FieldCandidate {
            line: 0,
            corners: quantity.corners,
            reading: api::parse_quantity_token("0 SCU", QuantityLayout::Isolated),
        })
    );
    assert_eq!(
        fields[0].price,
        FieldMatch::Single(FieldCandidate {
            line: 1,
            corners: price.corners,
            reading: api::parse_price_token("?/SCU", DecimalPrices::WholeOnly, None),
        })
    );
    for text in ["¤12c/SCU", "12µ/5CU", "12μ/SCU"] {
        let fields = layout
            .assign_numbers(profile, &[reading(text, 62.), reading("300/SCU", 62.)])
            .unwrap();
        assert!(
            matches!(&fields[0].price, FieldMatch::Ambiguous(lines) if lines.len() == 2),
            "{text}"
        );
    }
    let too_long = format!("{} SCU", "1".repeat(125));
    for text in ["0 SCLI", "125CU", "?SCU", "0 SCU", &too_long] {
        let mut lines = [quantity, reading(text, 46.), price, reading("300/SCU", 62.)];
        for _ in 0..2 {
            let fields = layout.assign_numbers(profile, &lines).unwrap();
            assert!(
                matches!(&fields[0].quantity, FieldMatch::Ambiguous(lines) if lines.len() == 2),
                "{text}"
            );
            assert!(matches!(&fields[0].price, FieldMatch::Ambiguous(lines) if lines.len() == 2));
            lines.reverse();
        }
    }
}

#[test]
fn the_entire_segment_must_clear_the_sloping_band_at_each_column() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let mut card = super::card(40., 100.);
    card.top = CardBorder::Detected([40., 56.]);
    card.bottom = CardBorder::Detected([100., 116.]);
    let layout = api::assess_layout(&panels, viewport, &[card]).unwrap();
    let profile = NumericProfile::new(0.8, 0.3, 0.6, DecimalPrices::WholeOnly).unwrap();
    let mut candidate = reading("333 SCU", 60.);
    let at_threshold = layout.assign_numbers(profile, &[candidate]).unwrap();
    assert!(matches!(at_threshold[0].quantity, FieldMatch::Single(_)));
    candidate.corners[0][0] -= 0.1;
    let boxes = [
        candidate,
        reading("300 SCU", 54.),
        reading("3,237SCU", 64.),
        reading("70/SCU", 70.),
        reading("12/SCU", 81.),
    ];
    let fields = layout.assign_numbers(profile, &boxes).unwrap();
    assert_eq!(fields[0].quantity, FieldMatch::Missing);
    assert_eq!(fields[0].price, FieldMatch::Missing);
    let aligned = NumericBox {
        corners: [[102., 69.], [154., 74.], [154., 80.], [102., 75.]],
        ..reading("3,237SCU", 69.)
    };
    let fields = layout.assign_numbers(profile, &[aligned]).unwrap();
    assert!(matches!(fields[0].price, FieldMatch::Single(_)));
}

#[test]
fn profiles_need_interior_ordered_bands_and_preserve_decimal_policy() {
    for (column, separator, end) in [
        (f64::NAN, 0.3, 0.6),
        (0., 0.3, 0.6),
        (1., 0.3, 0.6),
        (0.6, 0., 0.6),
        (0.6, f64::NAN, 0.6),
        (0.6, 0.3, 0.3),
        (0.6, 0.6, 0.3),
        (0.6, 0.3, f64::INFINITY),
        (0.6, 0.3, 1.),
    ] {
        assert!(NumericProfile::new(column, separator, end, DecimalPrices::Allowed).is_none());
    }
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(40., 100.)]).unwrap();
    let lines = [
        reading("333 SCU", 52.),
        reading("3,237SCU", 58.),
        reading("3.50/SCU", 62.),
    ];
    for decimals in [DecimalPrices::Allowed, DecimalPrices::WholeOnly] {
        let profile = NumericProfile::new(0.6, 0.3, 0.6, decimals).unwrap();
        let fields = layout.assign_numbers(profile, &lines).unwrap();
        assert_eq!(fields[0].quantity, FieldMatch::Missing);
        assert_eq!(
            fields[0].price,
            FieldMatch::Single(FieldCandidate {
                line: 2,
                corners: lines[2].corners,
                reading: api::parse_price_token("3.50/SCU", decimals, None),
            })
        );
    }
}

#[test]
fn rounding_cannot_turn_contact_with_a_sloping_separator_into_clearance() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let mut card = super::card(40., 100.);
    card.top = CardBorder::Detected([40., 77.]);
    card.bottom = CardBorder::Detected([100., 169.]);
    let layout = api::assess_layout(&panels, viewport, &[card]).unwrap();
    let profile = NumericProfile::new(0.6, 0.25, 0.75, DecimalPrices::WholeOnly).unwrap();
    let mut line = NumericBox {
        corners: [[128., 85.], [154., 85.], [154., 91.], [128., 91.]],
        ..reading("333 SCU", 85.)
    };
    let fields = layout.assign_numbers(profile, &[line]).unwrap();
    assert_eq!(fields[0].quantity, FieldMatch::Missing);
    line.corners[3][1] = 90.999;
    let fields = layout.assign_numbers(profile, &[line]).unwrap();
    assert!(matches!(fields[0].quantity, FieldMatch::Single(_)));
}
