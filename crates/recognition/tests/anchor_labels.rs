// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transient terminal-label evidence from the whole-frame search.

use tallyline_recognition::api::model::{
    AnchorLabel, AnchorLines, AnchorReadError, AnchorSettings,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

const REGION: [[f64; 2]; 4] = [[1., 1.], [12., 1.], [12., 10.], [1., 10.]];

struct Labels;

impl TextDetector for Labels {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        for text in [
            "CURRENT BALANCE 123456 aUEC",
            "COMMODITIES 123456",
            "SHIP INVENTORY",
            "SHOP INVENTORY 42",
            "CO\u{041c}MODITIES",
            "YOUR\nINVENTORIES",
            "AVAILABLE CARGO SIZE (SCU) 42",
            "COMMODITIES",
            "  Shop   inventory  ",
            "YOUR INVENTORIES",
            "AVAILABLE CARGO SIZE (SCU)",
        ] {
            lines.observe(text, REGION, None)?;
        }
        Ok(())
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_17__only_literal_labels_and_their_geometry_survive_a_locate_pass() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let result = api::find_text_anchors(&source, AnchorSettings::default(), &mut Labels).unwrap();
    let labels: Vec<_> = result
        .anchors()
        .iter()
        .map(|anchor| anchor.label())
        .collect();
    assert_eq!(
        labels,
        [
            AnchorLabel::Commodities,
            AnchorLabel::ShopInventory,
            AnchorLabel::YourInventories,
            AnchorLabel::AvailableCargoSize
        ]
    );
    assert!(
        result
            .anchors()
            .iter()
            .all(|anchor| anchor.corners() == REGION)
    );
    assert!(!format!("{result:?}").contains("123456"));
}

struct Inventory {
    seen: Vec<[u32; 2]>,
    smaller: Option<f64>,
}

impl TextDetector for Inventory {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.seen.push([tile.width(), tile.height()]);
        if tile.height() == 12 {
            lines.observe("COMMODITIES", REGION, None)?;
            lines.observe("SHOP INVENTORY", REGION, Some(9.0))?;
            lines.observe("YOUR INVENTORIES", REGION, self.smaller)?;
        } else {
            lines.observe("AVAILABLE CARGO SIZE", REGION, None)?;
        }
        Ok(())
    }
}

#[test]
fn retry_replaces_the_coarse_observations_and_uses_the_minimum_measured_cap() {
    let source = ImageRaster::new(32, 24, vec![0; 768]).unwrap();
    let settings = AnchorSettings::new(12, 2048, 8).unwrap();
    for smaller in [None, Some(7.99), Some(8.)] {
        let mut detector = Inventory {
            seen: Vec::new(),
            smaller,
        };
        let found = api::find_text_anchors(&source, settings, &mut detector).unwrap();
        if smaller == Some(8.) {
            assert_eq!(detector.seen, [[16, 12]]);
            assert_eq!(found.anchors().len(), 3);
            assert_eq!(
                found.anchors().first().unwrap().corners(),
                REGION.map(|point| point.map(|v| v * 2.))
            );
        } else {
            assert_eq!(detector.seen, [[16, 12], [32, 24]]);
            assert_eq!(found.anchors().len(), 1);
            assert_eq!(
                found.anchors().first().unwrap().label(),
                AnchorLabel::AvailableCargoSize
            );
            assert_eq!(found.anchors().first().unwrap().corners(), REGION);
        }
    }
    for cap in [f64::NAN, 0., 11., f64::INFINITY] {
        let mut detector = Inventory {
            seen: Vec::new(),
            smaller: Some(cap),
        };
        assert!(api::find_text_anchors(&source, settings, &mut detector).is_err());
    }
}

struct Batch<'a> {
    count: usize,
    text: &'a str,
}

impl TextDetector for Batch<'_> {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("COMMODITIES", REGION, None)?;
        for _ in 1..self.count {
            if let Err(failure) = lines.observe(self.text, REGION, None) {
                assert_eq!(lines.observe("SHOP INVENTORY", REGION, None), Err(failure));
                break;
            }
        }
        Ok(())
    }
}

#[test]
fn over_budget_lines_include_ignored_text_and_invalidate_a_whole_pass() {
    let source = ImageRaster::new(192, 16, vec![0; 192 * 16]).unwrap();
    let settings = AnchorSettings::default();
    let text = "private";
    let read = |image: &ImageRaster, count| {
        api::find_text_anchors(image, settings, &mut Batch { count, text })
    };
    let ok = read(&source, 800).unwrap();
    assert_eq!(ok.anchors().len(), 5);
    for count in [820, 1001] {
        assert_eq!(read(&source, count), Err(AnchorReadError::Limit));
    }
    let one = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    assert!(read(&one, 1000).is_ok());
    assert_eq!(read(&one, 1001), Err(AnchorReadError::Limit));
}

struct BadGeometry([[f64; 2]; 4]);

impl TextDetector for BadGeometry {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("SHOP INVENTORY", REGION, None)?;
        lines.observe("YOUR INVENTORIES", self.0, None)
    }
}

#[test]
fn a_malformed_later_label_invalidates_earlier_geometry() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let [a, b, c, d] = REGION;
    for invalid in [
        [a, b, d, c],
        [a, b, c, c],
        [b, c, d, a],
        [a, b, [17., 10.], d],
        [[f64::NAN, 1.], b, c, d],
    ] {
        assert_eq!(
            api::find_text_anchors(
                &source,
                AnchorSettings::default(),
                &mut BadGeometry(invalid)
            ),
            Err(AnchorReadError::Geometry)
        );
    }
}

struct InventoryLine([[f64; 2]; 4]);

impl TextDetector for InventoryLine {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("SHOP INVENTORY", self.0, Some(8.))
    }
}

#[test]
fn a_sloped_baseline_cannot_substitute_for_glyph_height() {
    let source = ImageRaster::new(32, 24, vec![0; 768]).unwrap();
    let mut detector = InventoryLine([[1., 1.], [13., 9.], [13., 11.], [1., 3.]]);
    assert_eq!(
        api::find_text_anchors(
            &source,
            AnchorSettings::new(12, 2048, 8).unwrap(),
            &mut detector
        ),
        Err(AnchorReadError::Geometry)
    );
}

#[test]
fn label_positions_include_each_window_offset_on_the_fractional_grid() {
    let source = ImageRaster::new(63, 23, vec![0; 63 * 23]).unwrap();
    let mut detector = InventoryLine(REGION);
    let found = api::find_text_anchors(
        &source,
        AnchorSettings::new(12, 1472, 8).unwrap(),
        &mut detector,
    )
    .unwrap();
    let [first, last]: &[_; 2] = found.anchors().try_into().unwrap();
    assert_eq!(
        first.corners(),
        REGION.map(|[x, y]| [x * 63. / 33., y * 23. / 12.])
    );
    assert_eq!(
        last.corners(),
        REGION.map(|[x, y]| [(x + 9.) * 63. / 33., y * 23. / 12.])
    );
}

struct LateFailure;

impl TextDetector for LateFailure {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("SHOP INVENTORY", REGION, None)?;
        if tile.height() == 24 {
            return Err(AnchorReadError::Detector);
        }
        Ok(())
    }
}

#[test]
fn native_failure_cannot_promote_a_coarse_label_without_a_cap_measurement() {
    let source = ImageRaster::new(32, 24, vec![0; 768]).unwrap();
    let result = api::find_text_anchors(
        &source,
        AnchorSettings::new(12, 2048, 8).unwrap(),
        &mut LateFailure,
    );
    assert_eq!(result, Err(AnchorReadError::Detector));
}

#[test]
fn excess_bytes_after_a_label_invalidate_the_pass_even_for_ignored_text() {
    let source = ImageRaster::new(16, 16, vec![0; 256]).unwrap();
    let settings = AnchorSettings::default();
    for length in [4096, 4097] {
        let text = "X".repeat(length);
        let mut detector = Batch {
            count: 2,
            text: &text,
        };
        let result = api::find_text_anchors(&source, settings, &mut detector);
        if length == 4096 {
            assert_eq!(result.unwrap().anchors().len(), 1);
        } else {
            assert_eq!(result, Err(AnchorReadError::Limit));
        }
    }
}
