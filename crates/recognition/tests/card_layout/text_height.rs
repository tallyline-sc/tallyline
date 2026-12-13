// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source heights after rectification, including perspective and missing evidence.

use super::{card, panels, prepare};
use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, GlyphSpan, LayoutRefusal, ListViewport, PanelGeometry, TextSize,
};

fn digit(height: f64) -> GlyphSpan {
    GlyphSpan {
        x: 120.,
        top: 60.,
        bottom: 60. + 2. * height,
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_17__working_magnification_never_promotes_a_small_price() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    for (height, band) in [
        (5.999, TextSize::TextTooSmall),
        (6., TextSize::SmallText),
        (7.999, TextSize::SmallText),
        (8., TextSize::Normal),
    ] {
        let spans = [digit(10.), digit(height)];
        let mut geometry = card(40., 100.);
        geometry.price_digits = &spans;
        let layout = api::assess_layout(&panels, viewport, &[geometry]).unwrap();
        assert_eq!(layout.price_size(), band);
        assert!((layout.minimum_observed_px().unwrap() - height).abs() < 1e-10);
    }
}

#[test]
fn the_smallest_complete_price_controls_the_capture_independently_of_location() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let spans = [digit(8.)];
    let mut first = card(40., 100.);
    first.price_digits = &spans;
    let second_span = [GlyphSpan {
        x: 120.,
        top: 130.,
        bottom: 144.,
    }];
    let mut second = card(110., 170.);
    second.price_digits = &second_span;
    let clipped_span = [GlyphSpan {
        x: 120.,
        top: 180.,
        bottom: 182.,
    }];
    let mut cut = card(174., 234.);
    cut.price_digits = &clipped_span;
    let layout = api::assess_layout(&panels, viewport, &[first, second, cut]).unwrap();
    assert_eq!(layout.price_size(), TextSize::SmallText);
    assert!((layout.minimum_observed_px().unwrap() - 7.).abs() < 1e-10);
    assert_eq!(layout.complete_indices().collect::<Vec<_>>(), [0, 1]);
    let location = [GlyphSpan {
        x: 10.,
        top: 2.,
        bottom: 7.,
    }];
    assert_eq!(
        api::location_text_size(&panels, &location),
        Ok(TextSize::TextTooSmall)
    );
    assert_eq!(
        api::location_text_size(&panels, &[]),
        Ok(TextSize::Unmeasured)
    );
    assert_eq!(
        api::location_text_size(&panels, &spans),
        Err(LayoutRefusal::Glyph)
    );
}

#[test]
fn an_unmeasured_complete_price_never_counts_as_normal() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    for (height, band) in [(8., TextSize::Unmeasured), (5., TextSize::TextTooSmall)] {
        let spans = [digit(height)];
        let mut first = card(40., 100.);
        first.price_digits = &spans;
        let layout = api::assess_layout(&panels, viewport, &[first, card(110., 170.)]).unwrap();
        assert_eq!(layout.price_size(), band);
    }
    for cards in [&[][..], &[card(26., 106.)][..]] {
        let layout = api::assess_layout(&panels, viewport, cards).unwrap();
        assert_eq!(layout.minimum_observed_px(), None);
        assert_eq!(layout.price_size(), TextSize::Unmeasured);
    }
}

#[test]
fn malformed_or_outside_ink_on_a_complete_card_refuses_the_whole_measurement() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let base = digit(8.);
    for invalid in [
        GlyphSpan { x: -1., ..base },
        GlyphSpan { x: 161., ..base },
        GlyphSpan {
            x: f64::NAN,
            ..base
        },
        GlyphSpan { top: 39., ..base },
        GlyphSpan {
            bottom: 100.,
            ..base
        },
        GlyphSpan {
            bottom: 60.,
            ..base
        },
        GlyphSpan {
            top: f64::INFINITY,
            ..base
        },
    ] {
        let spans = [base, invalid];
        let mut first = card(40., 100.);
        first.price_digits = &spans;
        assert_eq!(
            api::assess_layout(&panels, viewport, &[first]),
            Err(LayoutRefusal::Glyph)
        );
    }
    let many = [base; 129];
    let mut first = card(40., 100.);
    first.price_digits = &many;
    assert_eq!(
        api::assess_layout(&panels, viewport, &[first]),
        Err(LayoutRefusal::GlyphLimit)
    );
}

#[test]
fn the_same_working_height_can_require_different_actions_at_opposite_ends() {
    let panels = prepare(PanelGeometry {
        corners: [[32., 16.], [112., 16.], [92., 116.], [52., 116.]],
        output: [160, 200],
    })
    .unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let upper = [GlyphSpan {
        x: 80.,
        top: 50.,
        bottom: 66.,
    }];
    let lower = [GlyphSpan {
        x: 80.,
        top: 150.,
        bottom: 166.,
    }];
    let first = CardGeometry {
        price_digits: &upper,
        ..card(40., 100.)
    };
    let second = CardGeometry {
        price_digits: &lower,
        ..card(110., 170.)
    };
    let single = api::assess_layout(&panels, viewport, std::slice::from_ref(&first)).unwrap();
    assert_eq!(single.price_size(), TextSize::Normal);
    let combined = api::assess_layout(&panels, viewport, &[first, second]).unwrap();
    assert_eq!(combined.price_size(), TextSize::TextTooSmall);
    let expected = 200. * (166. / 366. - 150. / 350.);
    assert!((combined.minimum_observed_px().unwrap() - expected).abs() < 1e-10);
}

#[test]
fn a_diagonal_source_stroke_uses_both_coordinates_without_rounding() {
    let panels = prepare(PanelGeometry {
        corners: [[32., 16.], [96., 16.], [126., 112.], [62., 112.]],
        output: [160, 200],
    })
    .unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let spans = [digit(8.)];
    let geometry = CardGeometry {
        price_digits: &spans,
        ..card(40., 100.)
    };
    let layout = api::assess_layout(&panels, viewport, &[geometry]).unwrap();
    assert_eq!(layout.price_size(), TextSize::Normal);
    assert!((layout.minimum_observed_px().unwrap() - 2.4_f64.hypot(7.68)).abs() < 1e-10);
}

#[test]
fn exact_source_pixel_thresholds_survive_an_identity_mapping() {
    let panels = prepare(PanelGeometry {
        corners: [[32., 16.], [112., 16.], [112., 91.], [32., 91.]],
        output: [80, 75],
    })
    .unwrap();
    let viewport = ListViewport::new(4., 74., 50).unwrap();
    for (bottom, band) in [
        (48., TextSize::SmallText),
        (48.0_f64.next_down(), TextSize::TextTooSmall),
        (50., TextSize::Normal),
        (50.0_f64.next_down(), TextSize::SmallText),
    ] {
        let spans = [GlyphSpan {
            x: 65.,
            top: 42.,
            bottom,
        }];
        let geometry = CardGeometry {
            price_digits: &spans,
            ..card(20., 60.)
        };
        let layout = api::assess_layout(&panels, viewport, &[geometry]).unwrap();
        assert_eq!(layout.price_size(), band, "at {bottom:?}");
    }
}

#[test]
fn the_measured_column_determines_clearance_between_sloping_borders() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    for (x, expected) in [
        (120., Ok(TextSize::Normal)),
        (80., Err(LayoutRefusal::Glyph)),
        (10., Err(LayoutRefusal::Glyph)),
    ] {
        let spans = [GlyphSpan {
            x,
            top: 89.,
            bottom: 105.,
        }];
        let geometry = CardGeometry {
            top: CardBorder::Detected([40., 50.]),
            bottom: CardBorder::Detected([100., 110.]),
            name: None,
            price_digits: &spans,
        };
        let observed =
            api::assess_layout(&panels, viewport, &[geometry]).map(|layout| layout.price_size());
        assert_eq!(observed, expected);
    }
}
