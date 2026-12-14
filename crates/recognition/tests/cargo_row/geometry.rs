// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stroke, geometry and vocabulary checks for the cargo row.

use super::{CENTRES, Sizes, image, region, rendered};
use tallyline_recognition::api::model::{AnchorLines, AnchorReadError, AnchorSettings};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

#[test]
fn a_box_requires_consistent_strokes_above_the_frame_noise() {
    for weak in [false, true] {
        let raster = rendered(|x, y| {
            let dx = CENTRES
                .into_iter()
                .map(|centre| x.abs_diff(centre))
                .min()
                .unwrap_or_default();
            let dy = y.abs_diff(18);
            let code = if x > 56 {
                if (x + y) % 2 == 0 { 180 } else { 80 }
            } else if dx.max(dy) != 10 {
                128
            } else if weak {
                129
            } else if dy == 10 {
                248
            } else {
                8
            };
            u32::from_be_bytes([255, code, code, code])
        })
        .expect("fixed test raster");
        let result =
            api::find_text_anchors(&raster, AnchorSettings::default(), &mut Sizes(["8", "16"]))
                .expect("readable synthetic frame");
        assert!(!result.has_cargo_row(), "weak edges {weak}");
    }
}

struct AlternativeGeometry {
    left: [[f64; 2]; 4],
    right: [[f64; 2]; 4],
}

impl TextDetector for AlternativeGeometry {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("8", self.left, None)?;
        lines.observe("16", self.right, None)
    }
}

#[test]
fn the_two_readings_must_fit_their_outlines_and_follow_the_same_row() {
    let raster = image(2).expect("fixed test raster");
    for (left, right) in [
        (region(20.5, 18.), region(44.5, 18.)),
        (
            region(20.5, 6.),
            [[50.4, 12.4], [50.6, 24.4], [38.6, 24.6], [38.4, 12.6]],
        ),
    ] {
        let result = api::find_text_anchors(
            &raster,
            AnchorSettings::default(),
            &mut AlternativeGeometry { left, right },
        )
        .expect("valid quadrilaterals");
        assert!(!result.has_cargo_row(), "{left:?} {right:?}");
    }
}

#[test]
fn disconnected_speckles_are_not_a_box() {
    let raster = rendered(|x, y| {
        let dot = |x: i64, y: i64| x.abs() == 10 && [-7, -4, 0, 4, 8].contains(&y);
        let ink = CENTRES.into_iter().any(|centre| {
            let dx = i64::from(x) - i64::from(centre);
            let dy = i64::from(y) - 18;
            dot(dx, dy) || dot(dy, dx)
        });
        if ink { 0xffff_ffff } else { 0xff00_0000 }
    })
    .expect("fixed test raster");
    let result =
        api::find_text_anchors(&raster, AnchorSettings::default(), &mut Sizes(["8", "16"]))
            .expect("readable synthetic frame");
    assert!(!result.has_cargo_row());
}

#[test]
fn boxes_with_one_shared_divider_do_not_prove_separate_controls() {
    let raster = rendered(|x, y| {
        let on_edge = [20, 40]
            .into_iter()
            .any(|centre| x.abs_diff(centre).max(y.abs_diff(18)) == 10);
        if on_edge { 0xff00_0000 } else { 0xffff_ffff }
    })
    .expect("fixed test raster");
    for centre in [19.5, 20., 20.25, 20.5] {
        let mut detector = AlternativeGeometry {
            left: region(centre, 6.),
            right: region(40.5, 6.),
        };
        let result = api::find_text_anchors(&raster, AnchorSettings::default(), &mut detector)
            .expect("valid quadrilaterals");
        assert!(!result.has_cargo_row(), "centre {centre}");
    }
}

#[test]
fn the_size_hint_respects_the_closed_ordered_vocabulary_without_requiring_a_full_run() {
    let raster = image(2).expect("fixed test raster");
    for tokens in [
        ["1", "2"],
        ["2", "4"],
        ["4", "8"],
        ["8", "16"],
        ["16", "24"],
        ["24", "32"],
        ["1", "32"],
    ] {
        let found = api::find_text_anchors(&raster, AnchorSettings::default(), &mut Sizes(tokens))
            .expect("readable synthetic frame");
        assert!(found.has_cargo_row(), "{tokens:?}");
    }
    for tokens in [
        ["4", "2"],
        ["4", "4"],
        ["0", "1"],
        ["2", "5"],
        ["16", "64"],
        ["01", "2"],
        ["+1", "2"],
        ["I", "2"],
        ["1 2", "4"],
        ["1", "2 SCU"],
        ["8", "lb"],
    ] {
        let found = api::find_text_anchors(&raster, AnchorSettings::default(), &mut Sizes(tokens))
            .expect("readable synthetic frame");
        assert!(!found.has_cargo_row(), "{tokens:?}");
    }
}

#[test]
fn the_far_edge_needs_background_on_the_outside_of_the_stroke() {
    let source = rendered(|x, y| {
        let edge = [36, 60]
            .into_iter()
            .any(|c| x.abs_diff(c).max(y.abs_diff(18)) == 10);
        if edge { 0xffcc_cccc } else { 0xffbb_bbbb }
    })
    .expect("fixed raster");
    let mut detector = AlternativeGeometry {
        left: region(36.5, 6.),
        right: region(60.5, 6.),
    };
    let found = api::find_text_anchors(&source, AnchorSettings::default(), &mut detector)
        .expect("edge box");
    assert!(!found.has_cargo_row());
}

#[test]
fn four_short_strokes_with_large_gaps_do_not_outline_a_size() {
    let source = rendered(|x, y| {
        let edge = CENTRES.into_iter().any(|centre| {
            let dx = x.abs_diff(centre);
            let dy = y.abs_diff(18);
            dx.max(dy) == 10 && dx.min(dy) <= 5
        });
        if edge { 0xffcc_cccc } else { 0xffbb_bbbb }
    })
    .expect("fixed raster");
    let found = api::find_text_anchors(&source, AnchorSettings::default(), &mut Sizes(["8", "16"]))
        .expect("valid search");
    assert!(!found.has_cargo_row());
}

#[test]
fn regular_stripes_cannot_hide_the_frame_gradient_from_half_rate_sampling() {
    let mut pixels = Vec::new();
    for y in 0_u32..256 {
        for x in 0_u32..512 {
            let edge = CENTRES
                .into_iter()
                .any(|c| x.abs_diff(c).max(y.abs_diff(18)) == 10);
            pixels.push(if x < 60 {
                if edge { 0xff81_8181 } else { 0xff80_8080 }
            } else if (x + 1) % 4 < 2 {
                0xff11_1111
            } else {
                0xffee_eeee
            });
        }
    }
    let source = ImageRaster::new(512, 256, pixels).expect("fixed raster");
    let found = api::find_text_anchors(&source, AnchorSettings::default(), &mut Sizes(["8", "16"]))
        .expect("valid search");
    assert!(!found.has_cargo_row());
}
