// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo rows as structural evidence without field or upload decisions.

#[path = "cargo_row/geometry.rs"]
mod geometry;

use tallyline_recognition::api::model::{AnchorLines, AnchorReadError, AnchorSettings};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

const WIDTH: u32 = 72;
const HEIGHT: u32 = 36;
const CENTRES: [u32; 2] = [20, 44];

fn image(outlines: usize) -> Result<ImageRaster, AnchorReadError> {
    rendered(|x, y| {
        let ink = CENTRES.into_iter().enumerate().any(|(index, centre)| {
            let dx = x.abs_diff(centre);
            let dy = y.abs_diff(18);
            (index < outlines && dx.max(dy) == 10) || (dx == 2 && dy < 5)
        });
        if ink { 0xffe0_9050 } else { 0xff18_1820 }
    })
}

fn region(centre: f64, radius: f64) -> [[f64; 2]; 4] {
    [
        [centre - radius, 12.5],
        [centre + radius, 12.5],
        [centre + radius, 24.5],
        [centre - radius, 24.5],
    ]
}

struct Sizes<'a>([&'a str; 2]);

impl TextDetector for Sizes<'_> {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        for (size, centre) in self.0.into_iter().zip(CENTRES) {
            let x = f64::from(centre) + 0.5;
            lines.observe(size, region(x, 6.), None)?;
        }
        Ok(())
    }
}

#[test]
fn the_same_size_tokens_only_count_when_both_boxes_are_visible() {
    for outlines in 0..=2 {
        let raster = image(outlines).expect("fixed test raster");
        let result =
            api::find_text_anchors(&raster, AnchorSettings::default(), &mut Sizes(["24", "32"]))
                .expect("readable synthetic frame");
        assert_eq!(result.has_cargo_row(), outlines == 2, "{outlines} boxes");
        assert!(!result.has_separate_prices());
        assert!(result.anchors().is_empty());
    }
}

fn rendered(colour: impl Fn(u32, u32) -> u32) -> Result<ImageRaster, AnchorReadError> {
    let mut pixels = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            pixels.push(colour(x, y));
        }
    }
    ImageRaster::new(WIDTH, HEIGHT, pixels).map_err(|_| AnchorReadError::Geometry)
}

struct AcrossSeam {
    calls: usize,
}

impl TextDetector for AcrossSeam {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        assert_eq!(tile.width(), 54);
        if self.calls == 0 {
            lines.observe("8", region(20.5, 6.), None)?;
        } else {
            lines.observe("16", region(26.5, 6.), None)?;
        }
        self.calls += 1;
        Ok(())
    }
}

#[test]
fn two_windows_share_one_source_grid_in_both_polarities() {
    let settings = AnchorSettings::new(36, 1120, 8).expect("54 pixel test windows");
    let source = image(2).expect("fixed raster");
    let inverse = ImageRaster::new(
        WIDTH,
        HEIGHT,
        source
            .argb()
            .iter()
            .map(|pixel| pixel ^ 0x00ff_ffff)
            .collect(),
    )
    .expect("same size");
    for raster in [source, inverse] {
        let mut detector = AcrossSeam { calls: 0 };
        let found = api::find_text_anchors(&raster, settings, &mut detector).expect("two windows");
        assert_eq!(detector.calls, 2);
        assert!(found.has_cargo_row());
    }
}

struct Exhaust;

impl TextDetector for Exhaust {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        let corners = [[0., 0.], [256., 0.], [256., 256.], [0., 256.]];
        lines.observe("COMMODITIES", corners, None)?;
        for _ in 0..100 {
            if let Err(reason) = lines.observe("8", corners, None) {
                assert_eq!(reason, AnchorReadError::Limit);
                return Ok(());
            }
        }
        Ok(())
    }
}

#[test]
fn a_probe_limit_discards_the_pass_even_if_the_reader_ignores_the_error() {
    let raster = ImageRaster::new(256, 256, vec![0; 256 * 256]).expect("fixed test raster");
    let result = api::find_text_anchors(&raster, AnchorSettings::default(), &mut Exhaust);
    assert_eq!(result, Err(AnchorReadError::Limit));
}

#[test]
fn a_row_may_require_more_than_two_boxes_in_a_stricter_search_profile() {
    let raster = image(2).expect("fixed raster");
    let settings = AnchorSettings::default()
        .with_minimum_cargo_boxes(3)
        .expect("valid profile");
    let found =
        api::find_text_anchors(&raster, settings, &mut Sizes(["8", "16"])).expect("two boxes");
    assert!(!found.has_cargo_row());
    for invalid in [0, 1, 8, 255] {
        assert!(
            AnchorSettings::default()
                .with_minimum_cargo_boxes(invalid)
                .is_err()
        );
    }
}

struct ThreeBoxes;

impl TextDetector for ThreeBoxes {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        for (size, x) in [("32", 59.5), ("8", 13.5), ("16", 36.5), ("8", 13.5)] {
            lines.observe(size, region(x, 6.), None)?;
        }
        Ok(())
    }
}

#[test]
fn the_profile_counts_distinct_boxes_in_spatial_order_across_the_whole_search() {
    let source = rendered(|x, y| {
        let edge = [13, 36, 59]
            .into_iter()
            .any(|c| x.abs_diff(c).max(y.abs_diff(18)) == 10);
        if edge { 0xffcc_cccc } else { 0xffbb_bbbb }
    })
    .expect("fixed raster");
    for minimum in 2..=7 {
        let settings = AnchorSettings::default()
            .with_minimum_cargo_boxes(minimum)
            .expect("valid profile");
        let result =
            api::find_text_anchors(&source, settings, &mut ThreeBoxes).expect("valid search");
        assert_eq!(result.has_cargo_row(), minimum <= 3, "minimum {minimum}");
    }
}

struct ReducedOnly {
    calls: usize,
}

impl TextDetector for ReducedOnly {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.calls += 1;
        if tile.height() == HEIGHT / 2 {
            for (size, centre) in ["4", "8"].into_iter().zip(CENTRES) {
                let corners =
                    region(f64::from(centre) + 0.5, 6.).map(|point| point.map(|v| v * 0.5));
                lines.observe(size, corners, None)?;
            }
        }
        Ok(())
    }
}

#[test]
fn a_native_pass_without_boxes_replaces_the_coarse_cargo_row() {
    let source = image(2).expect("fixed raster");
    let settings = AnchorSettings::new(HEIGHT / 2, 2048, 8).expect("half height");
    let mut detector = ReducedOnly { calls: 0 };
    let found = api::find_text_anchors(&source, settings, &mut detector).expect("native retry");
    assert_eq!(detector.calls, 2);
    assert!(!found.has_cargo_row());
}

struct LateFailure;

impl TextDetector for LateFailure {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        Sizes(["8", "16"]).read_tile(tile, lines)?;
        assert_eq!(
            lines.observe("32", region(82., 6.), None),
            Err(AnchorReadError::Geometry)
        );
        Ok(())
    }
}

#[test]
fn a_late_malformed_box_disqualifies_earlier_evidence() {
    let source = image(2).expect("fixed raster");
    let found = api::find_text_anchors(&source, AnchorSettings::default(), &mut LateFailure);
    assert_eq!(found, Err(AnchorReadError::Geometry));
}

#[test]
fn a_failed_frame_fit_with_only_a_cargo_row_gets_the_language_hint() {
    use tallyline_recognition::api::model::LocateMiss;

    let source = image(2).expect("fixed raster");
    let found = api::find_text_anchors(&source, AnchorSettings::default(), &mut Sizes(["8", "16"]))
        .expect("cargo row");
    assert_eq!(
        found.after_failed_location(),
        LocateMiss::LayoutLabelsNotRecognised
    );
    let bare = image(0).expect("fixed raster");
    let found = api::find_text_anchors(&bare, AnchorSettings::default(), &mut Sizes(["8", "16"]))
        .expect("ordinary digits");
    assert_eq!(found.after_failed_location(), LocateMiss::WrongScreen);
}
