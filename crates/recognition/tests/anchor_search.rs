// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-raster anchor passes across wide and reduced captures.

use tallyline_recognition::api::model::{AnchorPass, AnchorRefusal, AnchorSettings};
use tallyline_shared_kernel::api::model::ImageRaster;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_17__coarse_pass_covers_the_entire_desktop_with_overlap_and_maps_tile_edges() {
    for (decoded, scaled) in [
        ([7680, 2160], [3840, 1080]),
        ([5120, 1440], [3840, 1080]),
        ([5760, 1080], [5760, 1080]),
        ([3440, 1440], [2580, 1080]),
        ([1366, 768], [1366, 768]),
        ([1919, 1079], [1919, 1079]),
    ] {
        let pass = AnchorPass::coarse(decoded, AnchorSettings::default()).unwrap();
        assert_eq!(pass.dimensions(), scaled);
        let mut end = 0;
        for tile in pass.tiles() {
            let [x, y] = tile.origin();
            let [width, height] = tile.dimensions();
            assert_eq!(y, 0);
            assert_eq!(height, scaled[1]);
            assert!(width <= 2048);
            if end == 0 {
                assert_eq!(x, 0);
            } else {
                assert!(x + 324 <= end);
            }
            assert!(x + width > end);
            end = x + width;
        }
        assert_eq!(end, scaled[0]);
        let last = pass.tiles().last().unwrap();
        let lower_right = last.dimensions().map(f64::from);
        assert_eq!(last.source_point(lower_right), Some(decoded.map(f64::from)));
        assert_eq!(last.source_point([lower_right[0] + 1.0, 0.0]), None);
        assert_eq!(last.source_point([f64::NAN, 1.0]), None);
        assert_eq!(last.source_point([0.0, f64::INFINITY]), None);
        assert_eq!(last.source_point([0.0, -0.5]), None);
    }
}

#[test]
fn retry_uses_native_resolution_only_for_missing_or_small_inventory_labels() {
    let source = [7680, 2160];
    let coarse = AnchorPass::coarse(source, AnchorSettings::default()).unwrap();
    for cap in [Some(8.0), Some(10.0)] {
        assert!(coarse.native_retry(cap).unwrap().is_none());
    }
    for cap in [0.0, -0.5, f64::NAN, f64::INFINITY, 1080.5] {
        assert!(coarse.native_retry(Some(cap)).is_err());
    }
    for cap in [None, Some(5.5), Some(7.999)] {
        let native = coarse.native_retry(cap).unwrap().unwrap();
        assert_eq!(native.dimensions(), source);
        assert!(native.native_retry(cap).unwrap().is_none());
        assert_eq!(
            native.tiles().last().unwrap().source_point([2048.0; 2]),
            Some([7680.0, 2160.0])
        );
        for y in [0, 1, 200, 756, 1512] {
            for x in 0..=7680 - 648 {
                assert!(native.tiles().iter().any(|tile| {
                    let [left, top] = tile.origin();
                    let [width, height] = tile.dimensions();
                    left <= x && x + 648 <= left + width && top <= y && y + 648 <= top + height
                }));
            }
        }
    }
    let small = AnchorPass::coarse([1280, 720], AnchorSettings::default()).unwrap();
    assert!(small.native_retry(None).unwrap().is_none());
}

#[test]
fn narrow_windows_fit_the_normalised_detector_and_extreme_schedules_refuse() {
    let settings = AnchorSettings::default();
    for decoded in [[3440, 720], [3841, 540], [1920, 480], [380, 1080]] {
        let pass = AnchorPass::coarse(decoded, settings).unwrap();
        assert_eq!(pass.dimensions(), decoded);
        assert!(pass.tiles().len() >= 2);
        for tile in pass.tiles() {
            let [w, h] = tile.dimensions();
            assert!(w.max(h) * 736 <= 2048 * w.min(h));
        }
    }
    for decoded in [[0, 1], [1, 0], [7680, 4320], [u32::MAX; 2]] {
        assert_eq!(
            AnchorPass::coarse(decoded, settings),
            Err(AnchorRefusal::Dimensions)
        );
    }
    for decoded in [[20_000_000, 1], [100_000, 200]] {
        assert_eq!(
            AnchorPass::coarse(decoded, settings),
            Err(AnchorRefusal::TileLimit)
        );
    }
    for height in [6823, 6824] {
        let coarse = AnchorPass::coarse([2400, height], settings).unwrap();
        assert_eq!(coarse.native_retry(None), Err(AnchorRefusal::TileLimit));
    }
}

#[test]
fn box_reduction_uses_fractional_source_coverage_and_keeps_each_channel() {
    let source = ImageRaster::new(
        3,
        3,
        vec![
            0xffff_0000,
            0xff00_ff00,
            0xff00_00ff,
            0xff00_0000,
            0xffff_ffff,
            0xff00_0000,
            0xff00_0000,
            0xff00_0000,
            0xff00_0000,
        ],
    )
    .unwrap();
    let settings = AnchorSettings::new(2, 2048, 8).unwrap();
    let pass = AnchorPass::coarse([3, 3], settings).unwrap();
    let tile = pass.tiles().first().unwrap();
    let raster = tile.raster(&source).unwrap();
    assert_eq!([raster.width(), raster.height()], [2, 2]);
    assert_eq!(
        raster.argb(),
        &[0xff8e_551c, 0xff1c_558e, 0xff1c_1c1c, 0xff1c_1c1c]
    );
    let native = pass.native_retry(None).unwrap().unwrap();
    assert_eq!(
        native.tiles().first().unwrap().raster(&source).unwrap(),
        source
    );
    assert_eq!(tile.raster(&raster), Err(AnchorRefusal::Dimensions));
    for (height, side, cap) in [
        (0, 2048, 8),
        (1081, 2048, 8),
        (1080, 735, 8),
        (1080, 2050, 8),
        (1080, 999, 8),
        (1080, 2048, 0),
        (1080, 2048, 1081),
    ] {
        assert!(AnchorSettings::new(height, side, cap).is_err());
    }
}

#[test]
fn shared_pixels_and_edges_agree_for_non_integral_reduction_across_seams() {
    let source = ImageRaster::new(
        31,
        11,
        (0..341)
            .map(|p| u32::from_be_bytes([(p % 256) as u8, 0, (p / 256) as u8, p as u8]))
            .collect(),
    )
    .unwrap();
    let pass = AnchorPass::coarse([31, 11], AnchorSettings::new(6, 1472, 8).unwrap()).unwrap();
    assert_eq!(pass.dimensions(), [17, 6]);
    let [first, last]: &[_; 2] = pass.tiles().try_into().unwrap();
    assert_eq!(first.origin(), [0, 0]);
    assert_eq!(last.origin(), [5, 0]);
    assert_eq!(
        first.source_point([6.5, 0.5]),
        last.source_point([1.5, 0.5])
    );
    assert_eq!(
        last.source_point([1.5, 0.5]),
        Some([6.5 * 31.0 / 17.0, 5.5 / 6.0])
    );
    let a = first.raster(&source).unwrap();
    let b = last.raster(&source).unwrap();
    let rows = a
        .argb()
        .as_chunks::<12>()
        .0
        .iter()
        .zip(b.argb().as_chunks::<12>().0);
    assert_eq!(rows.len(), 6);
    for (left, right) in rows {
        assert!(left.iter().skip(5).eq(right.iter().take(7)));
    }
    let full = pass.native_retry(None).unwrap().unwrap();
    let corner = full.tiles().last().unwrap().raster(&source).unwrap();
    assert_eq!(corner.argb().last(), source.argb().last());
    assert_eq!(corner.argb().first(), source.argb().get(9));
}

#[test]
fn repeated_reads_across_overlaps_are_charged_before_sampling() {
    let settings = AnchorSettings::default();
    assert_eq!(
        AnchorPass::coarse([1452, 12960], settings),
        Err(AnchorRefusal::TileLimit)
    );
    let coarse = AnchorPass::coarse([2400, 6000], settings).unwrap();
    assert_eq!(coarse.native_retry(None), Err(AnchorRefusal::TileLimit));
    let within_limit = AnchorPass::coarse([4320, 4320], settings).unwrap();
    assert!(within_limit.native_retry(None).unwrap().is_some());
}
