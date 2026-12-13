// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tone evidence from upright, privacy-filtered panels.

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    GeometryProvenance, PanelGeometry, PanelLimits, SuppliedPanels,
};
use tallyline_shared_kernel::api::model::ImageRaster;

fn supplied() -> SuppliedPanels {
    SuppliedPanels {
        shop: PanelGeometry {
            corners: [[0., 2.], [20., 2.], [20., 22.], [0., 22.]],
            output: [20, 20],
        },
        location: PanelGeometry {
            corners: [[20., 2.], [40., 2.], [40., 22.], [20., 22.]],
            output: [20, 20],
        },
        header: [[0., 0.], [40., 0.], [40., 1.], [0., 1.]],
        provenance: GeometryProvenance::Manual,
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__each_panel_keeps_its_own_luma_percentiles_and_unstretched_pixels() {
    let grey = |code: u8| u32::from_be_bytes([255, code, code, code]);
    let mut pixels = vec![grey(255); 40 * 2];
    for y in 0..20 {
        for x in 0..40 {
            let code = match (x, y) {
                (0..=2, 0) => 0,
                (0..=1, 19) => 255,
                (0..=19, 0..=9) => 64,
                (0..=19, _) => 192,
                (_, 0..=9) => 0,
                _ => 75,
            };
            pixels.push(grey(code));
        }
    }
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let before = source.clone();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let shop = panels.shop().tone().unwrap();
    let location = panels.location().tone().unwrap();
    assert_eq!((shop.samples(), shop.black(), shop.white()), (400, 64, 192));
    assert_eq!(
        (location.samples(), location.black(), location.white()),
        (400, 0, 75)
    );
    assert_eq!(panels.shop().raster().argb()[3], grey(64));
    assert_eq!(panels.shop().raster().argb()[380], grey(255));
    assert_eq!(source, before);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels_r_cap_7__partly_masked_samples_have_no_vote() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    geometry.location.output = [1, 1];
    let mut pixels = vec![0xff40_4040; 40 * 22];
    for secret in [0xffff_00ff, 0xffff_ffff] {
        pixels[..120].fill(secret);
        let source = ImageRaster::new(40, 22, pixels.clone()).unwrap();
        let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
        let tone = panels.shop().tone().unwrap();
        assert_eq!((tone.samples(), tone.black(), tone.white()), (380, 64, 64));
        assert_eq!(panels.shop().raster().argb()[0], 0xff00_0000);
        assert_eq!(panels.location().tone(), None);
        assert_eq!(panels.location().raster().argb(), [0xff3d_3d3d]);
    }
    geometry.shop.output = [40, 40];
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    let tone = panels.shop().tone().unwrap();
    assert_eq!(
        (tone.samples(), tone.black(), tone.white()),
        (37 * 40, 64, 64)
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__the_layout_stretch_clamps_outliers_and_abstains_for_flat_panels() {
    let grey = |code: u8| u32::from_be_bytes([255, code, code, code]);
    let mut pixels = vec![grey(50); 40 * 22];
    for y in 2..22 {
        pixels[y * 40 + 10..y * 40 + 20].fill(grey(150));
    }
    pixels[80..85].copy_from_slice(&[grey(0), grey(50), grey(100), grey(150), grey(255)]);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let layout = panels.shop().normalised_luma().unwrap();
    assert_eq!(layout.len(), 400);
    assert_eq!(layout.take(5).collect::<Vec<_>>(), [0, 0, 128, 255, 255]);
    assert_eq!(&panels.shop().raster().argb()[..5], &source.argb()[80..85]);
    assert!(panels.location().normalised_luma().is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__rank_boundaries_use_rounded_luma_instead_of_the_brightest_channel() {
    let mut pixels = vec![0xffff_0000; 40 * 22];
    for y in 2..22 {
        pixels[y * 40 + 20..y * 40 + 40].fill(0xff00_ff00);
    }
    pixels[80..84].fill(0xff00_00ff);
    pixels[84..87].fill(0xffff_ffff);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let shop = panels.shop().tone().unwrap();
    let location = panels.location().tone().unwrap();
    assert_eq!((shop.black(), shop.white()), (18, 255));
    assert_eq!((location.black(), location.white()), (182, 182));
    assert_eq!(panels.shop().normalised_luma().unwrap().nth(7), Some(39));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__fractional_ranks_round_up_after_mask_exclusion() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    let mut pixels = vec![0xff40_4040; 40 * 22];
    pixels[120..123].fill(0xff00_0000);
    pixels[123..125].fill(0xffff_ffff);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    let tone = panels.shop().tone().unwrap();
    assert_eq!((tone.samples(), tone.black(), tone.white()), (380, 64, 255));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels_r_cap_7__zero_weight_masked_neighbours_have_no_effect() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 3.], [0., 1.5]];
    let source = ImageRaster::new(40, 22, vec![0xff40_4040; 40 * 22]).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    assert_eq!(panels.shop().tone().unwrap().samples(), 393);
    assert_eq!(
        &panels.shop().raster().argb()[12..14],
        &[0xff40_4040, 0xff00_0000]
    );
}
