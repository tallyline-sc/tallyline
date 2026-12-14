// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Structural clues in a search pass carry no readings or admission decision.

use tallyline_recognition::api::model::{AnchorLines, AnchorReadError, AnchorSettings};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

const PRICE: &str = "¤1,234,567/SCU";

struct Pair<'a>(&'a str);

impl TextDetector for Pair<'_> {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe(PRICE, region(1., 1.), None)?;
        lines.observe(self.0, region(1., 9.), None)
    }
}

fn region(x: f64, y: f64) -> [[f64; 2]; 4] {
    [[x, y], [x + 12., y], [x + 12., y + 4.], [x, y + 4.]]
}

#[test]
fn separate_price_boxes_can_repeat_the_same_value_without_retaining_it() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let result =
        api::find_text_anchors(&source, AnchorSettings::default(), &mut Pair(PRICE)).unwrap();
    assert!(result.has_separate_prices());
    assert!(result.anchors().is_empty());
    assert!(!format!("{result:?}").contains("234"));
}

#[test]
fn the_layout_clue_requires_a_literal_glyph_digits_and_the_exact_unit() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let settings = AnchorSettings::default();
    for invalid in [
        "¤17/5CU",
        "¤17SCU",
        "¤17K/SCU",
        "¤17M/SCU",
        "¤1.34/SCU",
        "¤1O/SCU",
        "917/SCU",
        "817/SCU",
        "017/SCU",
        "117/SCU",
        "¤1,2,34/SCU",
        "¤/SCU",
        "example ¤17/SCU",
        "¤17/SCU 42",
        "¤17/scu",
    ] {
        let result = api::find_text_anchors(&source, settings, &mut Pair(invalid)).unwrap();
        assert!(!result.has_separate_prices(), "{invalid}");
    }
    for valid in ["¤17/SCU", "¤1.234/SCU", "¤1 234/SCU"] {
        let result = api::find_text_anchors(&source, settings, &mut Pair(valid)).unwrap();
        assert!(result.has_separate_prices(), "{valid}");
    }
}

struct Seam {
    calls: usize,
    second: [f64; 2],
}

impl TextDetector for Seam {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.calls += 1;
        if self.calls == 1 {
            lines.observe(PRICE, region(11., 1.), None)
        } else {
            let [x, y] = self.second;
            lines.observe("¤952/SCU", region(x, y), None)
        }
    }
}

#[test]
fn the_same_region_in_overlapping_windows_does_not_count_twice() {
    let source = ImageRaster::new(40, 16, vec![0; 640]).unwrap();
    let settings = AnchorSettings::new(16, 1472, 8).unwrap();
    for (second, separated) in [
        ([3., 1.], false),
        ([4., 1.5], false),
        ([3., 5.], false),
        ([3., 8.], true),
        ([16., 1.], true),
    ] {
        let mut detector = Seam { calls: 0, second };
        let result = api::find_text_anchors(&source, settings, &mut detector).unwrap();
        assert_eq!(detector.calls, 2);
        assert_eq!(result.has_separate_prices(), separated, "{second:?}");
    }
}

struct Retry;

impl TextDetector for Retry {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        if tile.height() == 16 {
            Pair(PRICE).read_tile(tile, lines)?;
        } else {
            lines.observe(PRICE, region(1., 25.), None)?;
        }
        Ok(())
    }
}

#[test]
fn native_retry_discards_provisional_price_clues() {
    let source = ImageRaster::new(32, 32, vec![0; 1024]).unwrap();
    let settings = AnchorSettings::new(16, 1472, 8).unwrap();
    let result = api::find_text_anchors(&source, settings, &mut Retry).unwrap();
    assert!(!result.has_separate_prices());
}

struct Sloped;

impl TextDetector for Sloped {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        let corners = [[2., 1.], [14., 7.], [13., 9.], [1., 3.]];
        lines.observe(PRICE, corners, None)?;
        lines.observe(PRICE, corners.map(|[x, y]| [x, y + 4.]), None)
    }
}

#[test]
fn separate_sloped_prices_can_share_horizontal_and_vertical_projections() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let result = api::find_text_anchors(&source, AnchorSettings::default(), &mut Sloped).unwrap();
    assert!(result.has_separate_prices());
}

struct Crowded(u32);

impl TextDetector for Crowded {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        for offset in 0..self.0 {
            let x = 1. + f64::from(offset) / 512.;
            if lines.observe(PRICE, region(x, 1.), None).is_err() {
                break;
            }
        }
        Ok(())
    }
}

#[test]
fn the_unresolved_pair_search_has_a_fixed_work_budget() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let settings = AnchorSettings::default();
    let result = api::find_text_anchors(&source, settings, &mut Crowded(256)).unwrap();
    assert!(!result.has_separate_prices());
    assert_eq!(
        api::find_text_anchors(&source, settings, &mut Crowded(257)),
        Err(AnchorReadError::Limit)
    );
}

struct InvalidAfterMatch;

impl TextDetector for InvalidAfterMatch {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        Pair(PRICE).read_tile(tile, lines)?;
        assert_eq!(
            lines.observe(PRICE, region(12., 1.), None),
            Err(AnchorReadError::Geometry)
        );
        Ok(())
    }
}

#[test]
fn a_new_price_must_have_valid_geometry_even_after_a_pair_matched() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let result = api::find_text_anchors(&source, AnchorSettings::default(), &mut InvalidAfterMatch);
    assert_eq!(result, Err(AnchorReadError::Geometry));
}

#[test]
fn the_reason_for_a_failed_fit_distinguishes_anchors_from_structure_alone() {
    use tallyline_recognition::api::model::LocateMiss;

    let source = ImageRaster::new(16, 16, vec![0; 256]).expect("fixed raster");
    for (second, miss) in [
        ("SHOP INVENTORY", LocateMiss::NotLocated),
        ("COMMODITIES", LocateMiss::NotLocated),
        ("AVAILABLE CARGO SIZE (SCU)", LocateMiss::NotLocated),
        (PRICE, LocateMiss::LayoutLabelsNotRecognised),
        ("unknown", LocateMiss::WrongScreen),
    ] {
        let result = api::find_text_anchors(&source, AnchorSettings::default(), &mut Pair(second))
            .expect("readable synthetic frame");
        assert_eq!(result.after_failed_location(), miss, "{second}");
    }
}
