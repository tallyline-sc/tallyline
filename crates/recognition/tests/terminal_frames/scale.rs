// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Profile-based working dimensions and independent source measurements.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, EstimatedPanels, PanelLimits, PanelRefusal,
    TextRatios,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

use super::{HEIGHT, LEFT_TITLE, SELECTOR, SHOP_TITLE, Titles, WIDTH};

#[test]
fn the_profile_can_only_complete_a_missing_frame() {
    let source = super::capture().unwrap();
    for estimate in [EstimatedPanels::Shop, EstimatedPanels::Location] {
        let pixels = (0..WIDTH * HEIGHT)
            .zip(source.argb())
            .map(|(p, &colour)| {
                let on_left = p % WIDTH < WIDTH / 2;
                if on_left == (estimate == EstimatedPanels::Location) {
                    0xff44_4444
                } else {
                    colour
                }
            })
            .collect();
        let image = ImageRaster::new(WIDTH, HEIGHT, pixels).unwrap();
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Titles { calls: 0 },
            super::profile().unwrap(),
        )
        .unwrap();
        let preview = search.profile_preview().unwrap();
        assert_eq!(preview.estimated(), estimate);
        let panels = search
            .working_scale(TextRatios::new(2.2, 2.2).unwrap())
            .unwrap()
            .prepare_preview(PanelLimits::default())
            .unwrap();
        assert_eq!(panels.provenance(), Some(estimate));
        assert_eq!(panels.shop().raster().width(), 200);
        assert_eq!(panels.location().raster().height(), 24);
        if estimate == EstimatedPanels::Shop {
            assert_eq!(panels.shop().raster().height(), 246);
            assert_eq!(search.location(), Some(preview.location()));
            assert_eq!(preview.shop()[0], [462., 59.]);
            assert_eq!(search.shop(), None);
        } else {
            assert_eq!(panels.shop().raster().height(), 260);
            assert_eq!(search.shop(), Some(preview.shop()));
            assert_eq!(preview.location(), SELECTOR);
            assert_eq!(search.location(), None);
        }
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_17__title_ink_sets_independent_scales_and_respects_the_estimated_header_cut() {
    let estimated =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    let ratios = TextRatios::new(0.55, 1.1).unwrap();
    for (source, origin, shop_height) in [
        (super::capture().unwrap(), None, 1040),
        (estimated, Some(EstimatedPanels::Both), 984),
    ] {
        let search = api::find_terminal_frames(
            &source,
            AnchorSettings::default(),
            &mut Titles { calls: 0 },
            super::profile().unwrap(),
        )
        .unwrap();
        let scale = search.working_scale(ratios).unwrap();
        assert_eq!(scale.estimated_price_px(), 5.5);
        assert_eq!(scale.estimated_location_px(), 11.);
        let panels = scale.prepare_preview(PanelLimits::default()).unwrap();
        assert_eq!(panels.provenance(), origin);
        assert!(panels.requires_privacy_confirmation());
        let shop = panels.shop().raster();
        let location = panels.location().raster();
        assert_eq!([shop.width(), shop.height()], [800, shop_height]);
        assert_eq!([location.width(), location.height()], [400, 48]);
        assert_eq!(shop.argb()[0], 0xff00_0000);
    }
}

#[test]
fn the_measured_outline_sets_the_scale_even_if_the_title_is_narrower_than_expected() {
    struct Narrow;
    impl TextDetector for Narrow {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            let mut narrower = SHOP_TITLE;
            narrower[1][0] -= 2.;
            narrower[2][0] -= 2.;
            lines.observe("SHOP INVENTORY", narrower, Some(10.))?;
            lines.observe("YOUR INVENTORIES", LEFT_TITLE, Some(10.))
        }
    }

    let image = super::capture().unwrap();
    let result = api::find_terminal_frames(
        &image,
        AnchorSettings::default(),
        &mut Narrow,
        super::profile().unwrap(),
    )
    .unwrap();
    assert_eq!(result.shop(), Some(super::SHOP));
    let panels = result
        .working_scale(TextRatios::new(1.1, 1.1).unwrap())
        .unwrap()
        .prepare_preview(PanelLimits::default())
        .unwrap();
    let shop = panels.shop().raster();
    assert_eq!([shop.width(), shop.height()], [400, 520]);
}

#[test]
fn missing_or_inconsistent_ink_cannot_set_the_working_scale() {
    struct Repeated(Option<f64>);
    impl TextDetector for Repeated {
        fn read_tile(
            &mut self,
            tile: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            Titles { calls: 0 }.read_tile(tile, lines)?;
            lines.observe("SHOP INVENTORY", SHOP_TITLE, self.0)
        }
    }

    let image = super::capture().unwrap();
    let ratios = TextRatios::new(0.84, 1.).unwrap();
    for cap in [None, Some(5.), Some(10.)] {
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Repeated(cap),
            super::profile().unwrap(),
        )
        .unwrap();
        assert_eq!(search.working_scale(ratios).is_some(), cap == Some(10.));
        assert!(
            search
                .prepare_preview([200, 260], [200, 24], PanelLimits::default())
                .is_ok()
        );
    }
}

#[test]
fn limits_apply_before_rendering_either_scaled_panel() {
    for invalid in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(TextRatios::new(invalid, 1.).is_none());
        assert!(TextRatios::new(1., invalid).is_none());
    }
    let image = super::capture().unwrap();
    let search = api::find_terminal_frames(
        &image,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        super::profile().unwrap(),
    )
    .unwrap();
    let scale = search
        .working_scale(TextRatios::new(2.2, 2.2).unwrap())
        .unwrap();
    let total = 200 * (260 + 24);
    let exact = PanelLimits::new(260, total, 1_000_000).unwrap();
    assert!(scale.prepare_preview(exact).is_ok());
    for (side, area, samples, reason) in [
        (259, total, 1_000_000, PanelRefusal::OutputLimit),
        (260, total - 1, 1_000_000, PanelRefusal::OutputLimit),
        (260, total, 1, PanelRefusal::SamplingLimit),
    ] {
        let limits = PanelLimits::new(side, area, samples).unwrap();
        assert_eq!(scale.prepare_preview(limits).err(), Some(reason));
    }
    for ratio in [f64::MIN_POSITIVE, 1000.] {
        let ratios = TextRatios::new(1., ratio).unwrap();
        let scale = search.working_scale(ratios).unwrap();
        assert_eq!(
            scale.prepare_preview(PanelLimits::default()).err(),
            Some(PanelRefusal::OutputLimit)
        );
    }
}

#[test]
fn the_working_map_preserves_the_local_cap_under_perspective() {
    let source = super::capture().unwrap();
    let mut pixels = source.argb().to_vec();
    for y in 45..305 {
        let inset = (y - 45) / 20;
        for x in 462 - inset..662 + inset {
            pixels[(y * WIDTH + x) as usize] = 0xff88_8888;
        }
    }
    let image = ImageRaster::new(WIDTH, HEIGHT, pixels).unwrap();
    let search = api::find_terminal_frames(
        &image,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        super::profile().unwrap(),
    )
    .unwrap();
    assert!(search.shop().is_some());
    let panels = search
        .working_scale(TextRatios::new(1.1, 1.1).unwrap())
        .unwrap()
        .prepare_preview(PanelLimits::default())
        .unwrap();
    let map = panels.shop().transform();
    let [x, y] = map.from_source([522., 64.]).unwrap();
    let [a, b] = map.to_source([x, y - 11.]).unwrap();
    let [c, d] = map.to_source([x, y + 11.]).unwrap();
    assert!(((a - c).hypot(b - d) - 11.).abs() < 0.02);
}
