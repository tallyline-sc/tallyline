// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Border evidence inside a single rectified shop panel.

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, CardLayout, GeometryProvenance, GlyphSpan, LayoutRefusal,
    ListViewport, PanelGeometry, PanelLimits, PanelRefusal, PreparedPanels, SuppliedPanels,
};
use tallyline_shared_kernel::api::model::ImageRaster;

pub(super) fn shop(
    scale: u32,
    masked: f64,
    pixel: impl Fn(u32, u32) -> u32,
) -> Result<PreparedPanels, PanelRefusal> {
    let width = 160 * scale;
    let height = 200 * scale;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.push(pixel(x / scale, y / scale));
        }
    }
    let source = ImageRaster::new(width, height, pixels).map_err(|_| PanelRefusal::Geometry)?;
    let w = f64::from(width);
    let h = f64::from(height);
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[0., 0.], [w, 0.], [w, h], [0., h]],
            output: [width, height],
        },
        location: PanelGeometry {
            corners: [[2., 140.], [30., 140.], [30., 164.], [2., 164.]],
            output: [28, 24],
        },
        header: [[0., 0.], [w, 0.], [w, masked], [0., masked]],
        provenance: GeometryProvenance::Manual,
    };
    api::prepare_panels(&source, &supplied, PanelLimits::default())
}

fn proposal(scale: u32) -> CardGeometry<'static> {
    let scale = f64::from(scale);
    CardGeometry {
        top: CardBorder::Estimated([49. * scale; 2]),
        bottom: CardBorder::Estimated([131. * scale; 2]),
        name: Some(62. * scale..73. * scale),
        price_digits: &[],
    }
}

#[test]
fn the_shop_supplies_both_edges_at_either_scale_and_polarity() {
    for scale in [1, 2] {
        let viewport =
            ListViewport::new(30. * f64::from(scale), 180. * f64::from(scale), 50).unwrap();
        for (ink, background) in [(0xffee_eeee, 0xff22_2222), (0xff00_0000, 0xffcc_cccc)] {
            let panels = shop(scale, 8., |_, y| {
                if matches!(y, 49..=50 | 129..=130) {
                    ink
                } else {
                    background
                }
            })
            .unwrap();
            let layout =
                api::measure_card_borders(&panels, viewport, &[proposal(scale)], 25).unwrap();
            assert_eq!(layout.cards(), &[CardLayout::Complete]);
            assert_eq!(layout.complete_indices().collect::<Vec<_>>(), [0]);
        }
    }
}

#[test]
fn an_interrupted_line_and_isolated_probe_hits_are_not_a_card_border() {
    let viewport = ListViewport::new(30., 180., 50).unwrap();
    for sparse in [false, true] {
        let panels = shop(1, 8., |x, y| {
            let present = if sparse {
                x % 5 == 2
            } else {
                !(60..100).contains(&x)
            };
            if matches!(y, 129..=130) || (present && matches!(y, 49..=50)) {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .unwrap();
        let layout = api::measure_card_borders(&panels, viewport, &[proposal(1)], 25).unwrap();
        assert_eq!(
            layout.cards(),
            &[CardLayout::PartialCard { name_for_gap: true }],
            "sparse {sparse}"
        );
    }
}

#[test]
fn competing_strokes_and_a_step_cannot_replace_the_estimated_edge() {
    let viewport = ListViewport::new(30., 180., 50).unwrap();
    let patterns: [fn(u32) -> bool; 4] =
        [|_| false, |y| y < 50, |y| matches!(y, 46 | 52), |y| y == 53];
    for foreground in patterns {
        let panels = shop(1, 8., |_, y| {
            if foreground(y) || matches!(y, 129..=130) {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .unwrap();
        let mut candidate = proposal(1);
        candidate.top = CardBorder::Detected([49.; 2]);
        let layout = api::measure_card_borders(&panels, viewport, &[candidate], 25).unwrap();
        assert_eq!(
            layout.cards(),
            &[CardLayout::PartialCard { name_for_gap: true }]
        );
    }
}

#[test]
fn a_window_cut_by_the_tabs_or_a_privacy_mask_cannot_supply_a_border() {
    for (top, mask) in [(46., 8.), (30., 47.)] {
        let panels = shop(1, mask, |_, y| {
            if matches!(y, 49..=50 | 129..=130) {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .unwrap();
        let viewport = ListViewport::new(top, 180., 50).unwrap();
        let layout = api::measure_card_borders(&panels, viewport, &[proposal(1)], 25).unwrap();
        assert_eq!(
            layout.cards(),
            &[CardLayout::PartialCard { name_for_gap: true }]
        );
    }
}

#[test]
fn opposite_scroll_cuts_have_no_complete_row_even_with_all_digits_in_view() {
    let viewport = ListViewport::new(30., 180., 50).unwrap();
    for missing in [50, 130] {
        let panels = shop(1, 8., |_, y| {
            if (y == 50 || y == 130) && y != missing {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .unwrap();
        let clipped = CardGeometry {
            price_digits: &[GlyphSpan {
                x: 128.,
                top: 72.,
                bottom: 80.,
            }],
            ..proposal(1)
        };
        let layout = api::measure_card_borders(&panels, viewport, &[clipped], 25).unwrap();
        assert_eq!(layout.complete_indices().count(), 0);
        assert!(layout.minimum_observed_px().is_none());
    }
}

#[test]
fn a_tilted_stroke_must_clear_the_margin_at_both_sides() {
    let panels = shop(1, 8., |x, y| {
        if y == 49 + x / 20 || y == 129 + x / 20 {
            0xffee_eeee
        } else {
            0xff22_2222
        }
    })
    .unwrap();
    let mut candidate = proposal(1);
    candidate.top = CardBorder::Estimated([50., 58.]);
    candidate.bottom = CardBorder::Estimated([130., 138.]);
    for (top, complete) in [(30., true), (45.5, false)] {
        let viewport = ListViewport::new(top, 180., 50).unwrap();
        let layout =
            api::measure_card_borders(&panels, viewport, std::slice::from_ref(&candidate), 25)
                .unwrap();
        assert_eq!(layout.complete_indices().count(), usize::from(complete));
    }
}

#[test]
fn one_stroke_in_the_gap_cannot_satisfy_two_separate_predictions() {
    let panels = shop(1, 8., |_, y| {
        if matches!(y, 49..=50 | 89..=90 | 129..=130) {
            0xffee_eeee
        } else {
            0xff22_2222
        }
    })
    .unwrap();
    let viewport = ListViewport::new(30., 180., 50).unwrap();
    let mut upper = proposal(1);
    upper.bottom = CardBorder::Estimated([88.; 2]);
    let mut lower = proposal(1);
    lower.top = CardBorder::Estimated([92.; 2]);
    lower.name = Some(99.0..110.0);
    let layout = api::measure_card_borders(&panels, viewport, &[upper, lower], 25).unwrap();
    assert_eq!(layout.complete_indices().count(), 0);
}

#[test]
fn the_background_outside_the_viewport_cannot_supply_a_stroke_flank() {
    let panels = shop(1, 8., |_, y| {
        if matches!(y, 45..=46 | 129..=130) {
            0xffee_eeee
        } else {
            0xff22_2222
        }
    })
    .unwrap();
    let viewport = ListViewport::new(45., 180., 10).unwrap();
    let layout = api::measure_card_borders(&panels, viewport, &[proposal(1)], 25).unwrap();
    assert_eq!(
        layout.cards(),
        &[CardLayout::PartialCard { name_for_gap: true }]
    );
}

#[test]
fn disconnected_halves_cannot_agree_just_by_falling_near_the_fitted_line() {
    let panels = shop(1, 8., |x, y| {
        let upper = if x < 80 { 48 } else { 50 };
        if y == upper || matches!(y, 129..=130) {
            0xffee_eeee
        } else {
            0xff22_2222
        }
    })
    .unwrap();
    let viewport = ListViewport::new(30., 180., 50).unwrap();
    let layout = api::measure_card_borders(&panels, viewport, &[proposal(1)], 25).unwrap();
    assert_eq!(
        layout.cards(),
        &[CardLayout::PartialCard { name_for_gap: true }]
    );
}

#[test]
fn independent_borders_preserve_the_original_indices_in_screen_order() {
    let panels = shop(1, 8., |_, y| {
        if matches!(y, 39..=40 | 91..=92 | 103..=104 | 159..=160) {
            0xffee_eeee
        } else {
            0xff22_2222
        }
    })
    .unwrap();
    let viewport = ListViewport::new(20., 190., 50).unwrap();
    let upper = CardGeometry {
        top: CardBorder::Estimated([40.; 2]),
        bottom: CardBorder::Estimated([92.; 2]),
        ..proposal(1)
    };
    let lower = CardGeometry {
        top: CardBorder::Estimated([104.; 2]),
        bottom: CardBorder::Estimated([160.; 2]),
        name: Some(114.0..125.0),
        ..proposal(1)
    };
    let layout = api::measure_card_borders(&panels, viewport, &[lower, upper], 25).unwrap();
    assert_eq!(layout.complete_indices().collect::<Vec<_>>(), [1, 0]);
}

#[test]
fn invalid_searches_and_impractical_batches_fail_before_measuring() {
    let panels = shop(1, 8., |_, _| 0xff22_2222).unwrap();
    let viewport = ListViewport::new(20., 190., 50).unwrap();
    for radius in [0, 101] {
        assert_eq!(
            api::measure_card_borders(&panels, viewport, &[proposal(1)], radius),
            Err(LayoutRefusal::Card)
        );
    }
    let invalid = CardGeometry {
        top: CardBorder::Detected([f64::NEG_INFINITY, 20.]),
        ..proposal(1)
    };
    assert_eq!(
        api::measure_card_borders(&panels, viewport, &[invalid], 25),
        Err(LayoutRefusal::Card)
    );
    assert_eq!(
        api::measure_card_borders(&panels, viewport, &vec![proposal(1); 129], 25),
        Err(LayoutRefusal::CardLimit)
    );
    let outside = ListViewport::new(20., 201., 50).unwrap();
    assert_eq!(
        api::measure_card_borders(&panels, outside, &[], 25),
        Err(LayoutRefusal::Viewport)
    );

    let wide = super::prepare(PanelGeometry {
        corners: [[32., 16.], [112., 16.], [112., 116.], [32., 116.]],
        output: [2048, 200],
    })
    .unwrap();
    assert_eq!(
        api::measure_card_borders(&wide, viewport, &vec![proposal(1); 128], 10),
        Err(LayoutRefusal::BorderLimit)
    );
}
