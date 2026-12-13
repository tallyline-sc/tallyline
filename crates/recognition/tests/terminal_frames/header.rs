// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Heading-based preview masking at the public terminal search boundary.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, CardBorder, CardGeometry, EstimatedPanels,
    GlyphSpan, ListViewport, PanelLimits, TextSize,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

use super::{HEIGHT, LEFT_TITLE, SHOP, SHOP_TITLE, Titles, WIDTH};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_7__a_measured_pair_masks_the_sloping_heading_band_before_filtering() {
    let source = super::capture().unwrap();
    let result = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        super::profile().unwrap(),
    )
    .unwrap();
    let preview = result
        .prepare_preview([200, 260], [200, 24], PanelLimits::default())
        .unwrap();
    assert_eq!(preview.provenance(), None);
    assert!(preview.requires_privacy_confirmation());
    let shop = preview.shop().raster().argb();
    assert_eq!(shop[24 * 200], 0xff88_8888);
    assert_eq!(shop[24 * 200 + 199], 0xff00_0000);
    assert_eq!(shop[25 * 200], 0xff88_8888);
    assert_eq!(preview.location().raster().argb(), &[0xff33_3333; 200 * 24]);
}

#[test]
fn the_header_label_must_be_above_both_inventory_titles() {
    struct Header(f64);
    impl TextDetector for Header {
        fn read_tile(
            &mut self,
            tile: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            Titles { calls: 0 }.read_tile(tile, lines)?;
            lines.observe(
                "COMMODITIES",
                [[100., 10.], [180., 10.], [180., self.0], [100., self.0]],
                None,
            )
        }
    }

    let image = super::capture().unwrap();
    for (bottom, allowed) in [
        (40., true),
        (55., false),
        (55.25, false),
        (60., false),
        (78., false),
    ] {
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Header(bottom),
            super::profile().unwrap(),
        )
        .unwrap();
        assert_eq!(
            search
                .prepare_preview([200, 260], [200, 24], PanelLimits::default())
                .is_ok(),
            allowed,
            "header bottom {bottom}"
        );
    }
}

#[test]
fn the_preview_uses_the_same_header_rule_when_the_profile_supplies_both_frames() {
    let source =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    let result = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        super::profile().unwrap(),
    )
    .unwrap();
    let preview = result
        .prepare_preview([200, 246], [200, 24], PanelLimits::default())
        .unwrap();
    assert_eq!(preview.provenance(), Some(EstimatedPanels::Both));
    assert!(preview.requires_privacy_confirmation());
    assert_eq!(
        preview.shop().transform().to_source([0., 0.]),
        Some([462., 59.])
    );
    assert_eq!(preview.shop().raster().argb()[0], 0xff00_0000);
    assert_eq!(preview.shop().raster().argb()[12 * 200], 0xff44_4444);
    assert_eq!(preview.location().raster().argb()[0], 0xff44_4444);
}

#[test]
fn a_repeated_title_cannot_move_the_header_into_the_shop() {
    struct Duplicated(f64);
    impl TextDetector for Duplicated {
        fn read_tile(
            &mut self,
            tile: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            Titles { calls: 0 }.read_tile(tile, lines)?;
            lines.observe(
                "SHOP INVENTORY",
                SHOP_TITLE.map(|[x, y]| [x, y + self.0]),
                Some(10.),
            )
        }
    }

    let image = super::capture().unwrap();
    for shift in [0., 0.75] {
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Duplicated(shift),
            super::profile().unwrap(),
        )
        .unwrap();
        assert_eq!(search.shop(), Some(SHOP));
        let result = search.prepare_preview([200, 260], [200, 24], PanelLimits::default());
        assert_eq!(result.is_ok(), shift == 0.);
    }
}

#[test]
fn the_mask_must_cover_the_heading_out_to_the_far_edge_of_the_shop() {
    struct Tilt(f64);
    impl TextDetector for Tilt {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            let sloped = SHOP_TITLE.map(|[x, y]| [x, y + (x - 482.) * self.0 / 80.]);
            lines.observe("SHOP INVENTORY", sloped, Some(10.))?;
            lines.observe("YOUR INVENTORIES", LEFT_TITLE, Some(10.))
        }
    }

    let image =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    for (rise, allowed) in [(7., true), (10.22, false), (11., false)] {
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Tilt(rise),
            super::profile().unwrap(),
        )
        .unwrap();
        assert!(search.profile_preview().is_some(), "projection {rise}");
        assert_eq!(
            search
                .prepare_preview([200, 246], [200, 24], PanelLimits::default())
                .is_ok(),
            allowed,
            "rise {rise}"
        );
    }
}

#[test]
fn neither_filter_can_mix_pixels_from_the_heading_band_into_a_preview() {
    let source = ImageRaster::new(
        WIDTH,
        HEIGHT,
        (0..WIDTH * HEIGHT)
            .map(|p| {
                let x = i64::from(p % WIDTH);
                let y = i64::from(p / WIDTH);
                if 502 * (y - 65) <= 4 * (x + 1 - 60) {
                    0xffff_0000
                } else {
                    0xff00_ff00
                }
            })
            .collect(),
    )
    .unwrap();
    let result = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        super::profile().unwrap(),
    )
    .unwrap();
    for (shop_size, location_size) in [([83, 91], [97, 13]), ([401, 495], [403, 51])] {
        let preview = result
            .prepare_preview(shop_size, location_size, PanelLimits::default())
            .unwrap();
        assert!(preview.requires_privacy_confirmation());
        for panel in [preview.shop(), preview.location()] {
            let pixels = panel.raster().argb();
            assert!(pixels.iter().all(|pixel| pixel & 0x00ff_0000 == 0));
            assert!(pixels.contains(&0xff00_ff00));
        }
        assert!(preview.shop().raster().argb().contains(&0xff00_0000));
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_17__both_preview_origins_preserve_the_price_and_location_source_scales() {
    let blank =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    for (source, origin) in [
        (super::capture().unwrap(), None),
        (blank, Some(EstimatedPanels::Both)),
    ] {
        let search = api::find_terminal_frames(
            &source,
            AnchorSettings::default(),
            &mut Titles { calls: 0 },
            super::profile().unwrap(),
        )
        .unwrap();
        let preview = search
            .prepare_preview([400, 520], [200, 24], PanelLimits::default())
            .unwrap();
        let viewport = ListViewport::new(80., 500., 50).unwrap();
        let digit = GlyphSpan {
            x: 180.,
            top: 125.,
            bottom: 139.,
        };
        let card = CardGeometry {
            top: CardBorder::Detected([100.; 2]),
            bottom: CardBorder::Detected([180.; 2]),
            name: None,
            price_digits: &[digit],
        };
        let clipped = CardGeometry {
            top: CardBorder::Detected([70.; 2]),
            bottom: CardBorder::Detected([95.; 2]),
            price_digits: &[GlyphSpan {
                top: 87.,
                bottom: 89.,
                ..digit
            }],
            name: None,
        };
        let layout = api::assess_layout(&preview, viewport, &[clipped, card]).unwrap();
        assert!(layout.complete_indices().eq([1]));
        assert_eq!(layout.price_size(), TextSize::SmallText);
        let letter = GlyphSpan {
            x: 20.,
            top: 4.,
            bottom: 13.,
        };
        assert_eq!(
            api::location_text_size(&preview, &[letter]),
            Ok(TextSize::Normal)
        );
        assert_eq!(preview.provenance(), origin);
        assert!(preview.requires_privacy_confirmation());
    }
}
