// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Numeric bands and cargo strips on a single prepared raster.

use super::{Detector, card, panels};
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    DecimalPrices, FieldMatch, LayoutRefusal, ListViewport, NumericProfile, PriceToken, ShopLines,
};
use tallyline_shared_kernel::api::model::ImageRaster;

#[test]
fn r_ocr_5__a_price_band_overlapping_the_size_strip_cannot_hide_a_competing_price() {
    let panels = panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout = api::assess_layout(&panels, viewport, &[card(40., 140.)]).expect("full card");
    let profile = |end| {
        NumericProfile::new(0.3, 0.3, end, DecimalPrices::WholeOnly).expect("ordered field bands")
    };
    let mut detector = Detector(&[("25/SCU", 76.), ("26/SCU", 108.)]);
    assert_eq!(
        layout.read_shop_fields(&panels, &mut detector, profile(0.75)),
        Err(LayoutRefusal::Field)
    );
    let shop = layout
        .read_shop_fields(&panels, &mut detector, profile(0.68))
        .expect("touching boundaries without overlap");
    assert_eq!(shop.numbers().len(), 1);
}

struct Rectified<'a> {
    text: &'a str,
    crop: &'a ImageRaster,
    first: Option<std::ops::Range<u32>>,
}

impl api::ShopDetector for Rectified<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        let corners = |y| [[32., y], [152., y], [152., y + 24.], [32., y + 24.]];
        lines.observe_rectified("1 SCU", corners(43.), self.crop, Some(8..11))?;
        lines.observe_rectified(self.text, corners(75.), self.crop, self.first.clone())
    }
}

fn price_pixels() -> Vec<u32> {
    (0..120 * 24)
        .map(|index| {
            let (x, y) = (index % 120, index / 120);
            let sides = matches!(x, 5 | 6 | 19 | 20) && (2..22).contains(&y);
            let bars = matches!(y, 4 | 5 | 18 | 19) && (5..21).contains(&x);
            let digit = (27..30).contains(&x) && (2..22).contains(&y);
            if sides || bars || digit {
                0xffdd_cc88
            } else {
                0xff20_2020
            }
        })
        .collect()
}

#[test]
fn r_ocr_5__only_a_separate_currency_mark_and_a_clear_emission_resolve_a_leading_digit() {
    let panels = panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout = api::assess_layout(&panels, viewport, &[card(40., 140.)]).expect("full card");
    let precision = DecimalPrices::WholeOnly;
    let profile = NumericProfile::new(0.5, 0.3, 0.65, precision).expect("numeric bands");
    let crop = ImageRaster::new(120, 24, price_pixels()).expect("price crop");
    let mut plain = crop.argb().to_vec();
    plain[2 * 120..4 * 120].fill(0xff20_2020);
    plain[20 * 120..22 * 120].fill(0xff20_2020);
    let zero = ImageRaster::new(120, 24, plain.clone()).expect("zero without diagonal tips");
    for y in [2, 21] {
        for x in [5, 20] {
            plain[y * 120 + x] = 0xffdd_cc88;
        }
    }
    let speckled = ImageRaster::new(120, 24, plain).expect("unconnected corners");
    let mut divided = price_pixels();
    divided[9 * 120 + 5..9 * 120 + 21].fill(0xffdd_cc88);
    let eight = ImageRaster::new(120, 24, divided).expect("two enclosed openings");
    let mut debris = price_pixels();
    debris[22..25].fill(0xffdd_cc88);
    let clipped = ImageRaster::new(120, 24, debris.clone()).expect("clipped neighbour");
    debris[22..25].fill(0xff20_2020);
    debris[9 * 120 + 22..9 * 120 + 25].fill(0xffdd_cc88);
    let fleck = ImageRaster::new(120, 24, debris).expect("short neighbour");
    for (text, image, first, expected) in [
        ("98,585/SCU", &crop, Some(10..14), "¤8,585/SCU"),
        ("8235/SCU", &crop, Some(10..14), "¤235/SCU"),
        ("8 1,000/SCU", &crop, Some(10..14), "¤1,000/SCU"),
        ("α 1,000/SCU", &crop, Some(10..14), "¤1,000/SCU"),
        ("α1,000/SCU", &crop, Some(27..30), ""),
        ("α1,000/SCU", &zero, Some(10..14), ""),
        (" 115/SCU", &crop, Some(27..30), "115/SCU"),
        ("8,585/SCU", &crop, Some(27..30), "8,585/SCU"),
        ("115/SCU", &crop, Some(27..30), "115/SCU"),
        ("98,585/SCU", &crop, Some(19..29), ""),
        ("98,585/SCU", &crop, Some(22..25), ""),
        ("98,585/SCU", &crop, Some(42..46), ""),
        ("98,585/SCU", &crop, None, ""),
        ("98,585/SCU", &zero, Some(10..14), ""),
        ("8235/SCU", &speckled, Some(10..14), ""),
        ("8235/SCU", &eight, Some(10..14), ""),
        ("98,585/SCU", &clipped, Some(22..25), ""),
        ("98,585/SCU", &fleck, Some(22..25), ""),
    ] {
        let mut detector = Rectified {
            text,
            crop: image,
            first,
        };
        let shop = layout
            .read_shop_fields(&panels, &mut detector, profile)
            .expect("single pass");
        let fields = &shop.numbers()[0];
        assert!(matches!(fields.quantity, FieldMatch::Single(_)));
        let FieldMatch::Single(price) = &fields.price else {
            panic!("expected a price field");
        };
        let result = if expected.is_empty() {
            api::parse_price_token(text, precision, None)
        } else if expected.starts_with('¤') {
            api::parse_price_token(expected, precision, None)
        } else {
            let PriceToken::Ambiguous { as_read, .. } =
                api::parse_price_token(text, precision, None)
            else {
                panic!("expected an ambiguous unaligned price");
            };
            PriceToken::AsRead(as_read)
        };
        assert_eq!(price.reading, result, "{text}");
    }
}

#[test]
fn currency_alignment_uses_the_same_shape_across_scale_and_polarity() {
    use tallyline_recognition::api::model::PriceGeometry;

    let source = price_pixels();
    for scale in [1_u32, 2, 4] {
        let (width, height) = (60 * scale, 12 * scale);
        for invert in [0, 0x00ff_ffff] {
            let pixels = (0..width * height)
                .map(|index| {
                    let x = index % width * 2 / scale;
                    let y = index / width * 2 / scale;
                    source[(y * 120 + x) as usize] ^ invert
                })
                .collect();
            let crop = ImageRaster::new(width, height, pixels).expect("scaled crop");
            let (w, h) = (f64::from(width), f64::from(height));
            let bounds = [[0., 0.], [w, 0.], [w, h], [0., h]];
            let span = 5 * scale..7 * scale;
            let evidence = PriceGeometry::measure(&crop, bounds, [width, height], span);
            assert!(evidence.is_some(), "scale {scale}, inversion {invert}");
        }
    }
}

#[test]
fn r_ocr_5__currency_measurement_rejects_rotated_crops_and_invalid_frame_spans() {
    use tallyline_recognition::api::model::PriceGeometry;

    let image = ImageRaster::new(120, 24, price_pixels()).expect("price crop");
    let corners = [[32., 75.], [152., 75.], [152., 99.], [32., 99.]];
    let measure = |points, first| PriceGeometry::measure(&image, points, [160, 200], first);
    assert!(measure(corners, 10..14).is_some());
    assert!(measure(corners, 10..10).is_none());
    assert!(measure(corners, 10..121).is_none());
    let [a, b, c, d] = corners;
    assert!(measure([b, c, d, a], 10..14).is_none());
    assert!(measure([c, d, a, b], 10..14).is_none());
    let larger = [[32., 75.], [153., 75.], [153., 99.], [32., 99.]];
    assert!(measure(larger, 10..14).is_none());
}

#[test]
fn r_ocr_5__competing_prices_share_one_panel_budget_without_losing_candidates() {
    struct OverlappingPrices(ImageRaster);
    impl api::ShopDetector for OverlappingPrices {
        fn read_shop(
            &mut self,
            _: &ImageRaster,
            lines: &mut ShopLines<'_>,
        ) -> Result<(), LayoutRefusal> {
            for _ in 0..12 {
                Rectified {
                    text: "98,585/SCU",
                    crop: &self.0,
                    first: Some(10..14),
                }
                .read_shop(&self.0, lines)?;
            }
            Ok(())
        }
    }

    let panels = panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout = api::assess_layout(&panels, viewport, &[card(40., 140.)]).expect("full card");
    let profile = NumericProfile::new(0.5, 0.3, 0.65, DecimalPrices::WholeOnly).expect("bands");
    let mut detector = OverlappingPrices(ImageRaster::new(120, 24, price_pixels()).expect("crop"));
    let shop = layout
        .read_shop_fields(&panels, &mut detector, profile)
        .expect("shop");
    let FieldMatch::Ambiguous(prices) = &shop.numbers()[0].price else {
        panic!("expected competing prices");
    };
    assert_eq!(prices.len(), 12);
    let funded = 160 * 200 / (120 * 24);
    assert!(
        prices[..funded]
            .iter()
            .all(|p| matches!(p.reading, PriceToken::CurrencyGlyph(_)))
    );
    assert!(matches!(
        prices[funded].reading,
        PriceToken::Ambiguous { .. }
    ));
}
