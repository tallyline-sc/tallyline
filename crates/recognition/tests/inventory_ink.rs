// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decisions to repeat a reduced search based on transient inventory crops.

use tallyline_recognition::api::model::{
    AnchorLabel, AnchorLines, AnchorReadError, AnchorSettings,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

const REGION: [[f64; 2]; 4] = [[8., 4.], [120., 4.], [120., 24.], [8., 24.]];
const DARK: u32 = 0xff20_2020;
const LIGHT: u32 = 0xffdc_dcdc;

struct Reader<'a> {
    text: &'a str,
    crop: &'a ImageRaster,
    corners: [[f64; 2]; 4],
}

impl TextDetector for Reader<'_> {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        if tile.height() == 64 {
            lines.observe_rectified(self.text, self.corners, self.crop)
        } else {
            lines.observe("COMMODITIES", REGION, None)
        }
    }
}

fn first_label(reader: &mut dyn TextDetector) -> Result<Option<AnchorLabel>, AnchorReadError> {
    let source =
        ImageRaster::new(256, 128, vec![DARK; 256 * 128]).map_err(|_| AnchorReadError::Geometry)?;
    let settings = AnchorSettings::new(64, 2048, 8).map_err(AnchorReadError::Window)?;
    let result = api::find_text_anchors(&source, settings, reader)?;
    Ok(result.anchors().first().map(|anchor| anchor.label()))
}

fn stroke(x: u32, y: u32, height: u32) -> bool {
    if !(4..108).contains(&x) || !(6..6 + height).contains(&y) {
        return false;
    }
    let column = (x - 4) % 8;
    column == 0 || column == 4 || (column < 4 && y == 6 + height / 2)
}

fn raster(pixel: impl Fn(u32, u32) -> u32) -> Result<ImageRaster, AnchorReadError> {
    ImageRaster::new(
        112,
        20,
        (0..112 * 20).map(|p| pixel(p % 112, p / 112)).collect(),
    )
    .map_err(|_| AnchorReadError::Geometry)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_17__inventory_ink_controls_retry_inside_the_same_expanded_box() {
    for (foreground, background) in [(LIGHT, DARK), (DARK, LIGHT)] {
        for (height, expected) in [
            (7, AnchorLabel::Commodities),
            (8, AnchorLabel::ShopInventory),
        ] {
            let crop = raster(|x, y| {
                if stroke(x, y, height) {
                    foreground
                } else {
                    background
                }
            })
            .unwrap();
            let mut reader = Reader {
                text: " SHOP  Inventory ",
                crop: &crop,
                corners: REGION,
            };
            assert_eq!(
                first_label(&mut reader),
                Ok(Some(expected)),
                "height {height}"
            );
        }
    }
}

#[test]
fn ambiguous_ink_keeps_the_native_retry() {
    let backgrounds = [
        ("flat", raster(|_, _| DARK)),
        (
            "one code of noise",
            raster(|x, y| {
                if stroke(x, y, 8) {
                    DARK + 0x0001_0101
                } else {
                    DARK
                }
            }),
        ),
        (
            "clipped",
            raster(|x, y| if stroke(x, y + 6, 8) { LIGHT } else { DARK }),
        ),
        (
            "rule",
            raster(|x, y| {
                if stroke(x, y, 8) || y == 16 {
                    LIGHT
                } else {
                    DARK
                }
            }),
        ),
        (
            "speck",
            raster(|x, y| {
                if stroke(x, y, 8) || (x, y) == (4, 2) {
                    LIGHT
                } else {
                    DARK
                }
            }),
        ),
        (
            "stripes",
            raster(|x, y| {
                if (4..108).contains(&x) && x % 8 == 4 && (4..16).contains(&y) {
                    LIGHT
                } else {
                    DARK
                }
            }),
        ),
        (
            "blocks",
            raster(|x, y| {
                if (4..108).contains(&x) && (x - 4) % 8 < 5 && (4..16).contains(&y) {
                    LIGHT
                } else {
                    DARK
                }
            }),
        ),
    ];
    for (name, image) in backgrounds {
        let crop = image.unwrap();
        let mut reader = Reader {
            text: "SHOP INVENTORY",
            crop: &crop,
            corners: REGION,
        };
        assert_eq!(
            first_label(&mut reader),
            Ok(Some(AnchorLabel::Commodities)),
            "{name}"
        );
    }
}

#[test]
fn retry_uses_each_letter_in_window_coordinates() {
    let crop = raster(|x, y| if stroke(x, y, 8) { LIGHT } else { DARK }).unwrap();
    let tilted = [[8., 2.], [120., 10.], [120., 30.], [8., 22.]];
    let mut perspective = tilted;
    perspective[2][1] -= 0.001;
    let sheared = [[0., 4.], [112., 4.], [128., 16.], [16., 16.]];
    let rescaled = [[8., 4.], [120., 4.], [120., 14.], [8., 14.]];
    for (corners, expected) in [
        (tilted, AnchorLabel::ShopInventory),
        (perspective, AnchorLabel::Commodities),
        (sheared, AnchorLabel::Commodities),
        (rescaled, AnchorLabel::Commodities),
    ] {
        let mut reader = Reader {
            text: "SHOP INVENTORY",
            crop: &crop,
            corners,
        };
        assert_eq!(first_label(&mut reader), Ok(Some(expected)), "{corners:?}");
    }
}

#[test]
fn the_left_label_needs_all_fifteen_letters() {
    let image = raster(|x, y| {
        let local = (x + 5) % 7;
        let ink = (2..107).contains(&x)
            && (5..14).contains(&y)
            && (local == 0 || local == 4 || (local < 4 && y == 9));
        if ink { LIGHT } else { DARK }
    })
    .unwrap();
    let mut reader = Reader {
        text: "YOUR INVENTORIES",
        crop: &image,
        corners: REGION,
    };
    assert_eq!(
        first_label(&mut reader),
        Ok(Some(AnchorLabel::YourInventories))
    );
    reader.text = "SHOP INVENTORY";
    assert_eq!(first_label(&mut reader), Ok(Some(AnchorLabel::Commodities)));
}

struct Repeated<'a> {
    crop: &'a ImageRaster,
    per_window: usize,
}

impl TextDetector for Repeated<'_> {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe_rectified("COMMODITIES", REGION, self.crop)?;
        for _ in 0..self.per_window {
            if lines
                .observe_rectified("SHOP INVENTORY", REGION, self.crop)
                .is_err()
            {
                break;
            }
        }
        Ok(())
    }
}

#[test]
fn the_final_inventory_measurement_is_in_decoded_pixels_even_after_a_retry() {
    let source = ImageRaster::new(256, 128, vec![DARK; 256 * 128]).unwrap();
    let reduced = AnchorSettings::new(64, 2048, 8).unwrap();
    for (settings, height, expected) in [
        (AnchorSettings::default(), 8, 8.),
        (reduced, 8, 16.),
        (reduced, 7, 7.),
    ] {
        let crop = raster(|x, y| if stroke(x, y, height) { LIGHT } else { DARK }).unwrap();
        let mut reader = Repeated {
            crop: &crop,
            per_window: 1,
        };
        let evidence = api::find_text_anchors(&source, settings, &mut reader).unwrap();
        let labels = evidence.anchors();
        assert_eq!(labels.len(), 2);
        let (header, shop) = (labels[0], labels[1]);
        assert_eq!(header.source_cap_px(), None);
        assert_eq!(shop.source_cap_px(), Some(expected));
    }
}

#[test]
fn the_decoded_letter_span_accounts_for_both_axes_of_a_rounded_search_grid() {
    let source = ImageRaster::new(256, 129, vec![DARK; 256 * 129]).unwrap();
    let reduced = AnchorSettings::new(64, 2048, 8).unwrap();
    let image = raster(|x, y| if stroke(x, y, 9) { LIGHT } else { DARK }).unwrap();
    let mut reader = Reader {
        text: "SHOP INVENTORY",
        crop: &image,
        corners: [[1., 4.], [113., 4.], [125., 20.], [13., 20.]],
    };
    let evidence = api::find_text_anchors(&source, reduced, &mut reader).unwrap();
    let measured = evidence.anchors()[0].source_cap_px().unwrap();
    let expected = 9. / 20. * (12_f64 * 256. / 127.).hypot(16. * 129. / 64.);
    assert!((measured - expected).abs() < 1e-10);
}

#[test]
fn inventory_lines_share_the_pixel_budget_on_native_and_reduced_passes() {
    let crop = raster(|x, y| if stroke(x, y, 8) { LIGHT } else { DARK }).unwrap();
    let source = ImageRaster::new(512, 128, vec![DARK; 512 * 128]).unwrap();
    let settings = AnchorSettings::new(64, 2048, 8).unwrap();
    let mut reader = Repeated {
        crop: &crop,
        per_window: 234,
    };
    let result = api::find_text_anchors(&source, settings, &mut reader).unwrap();
    assert_eq!(result.anchors().len(), 470);
    let native = api::find_text_anchors(&source, AnchorSettings::default(), &mut reader).unwrap();
    assert_eq!(native.anchors().len(), 470);
    reader.per_window += 1;
    assert_eq!(
        api::find_text_anchors(&source, settings, &mut reader),
        Err(AnchorReadError::Limit)
    );
    assert_eq!(
        api::find_text_anchors(&source, AnchorSettings::default(), &mut reader),
        Err(AnchorReadError::Limit)
    );
}

#[test]
fn disconnected_speck_cannot_extend_the_shortest_letter() {
    let image = raster(|x, y| {
        let height = if x < 12 { 7 } else { 8 };
        if stroke(x, y, height) || (x, y) == (6, 13) {
            LIGHT
        } else {
            DARK
        }
    })
    .unwrap();
    let mut reader = Reader {
        text: "SHOP INVENTORY",
        crop: &image,
        corners: REGION,
    };
    assert_eq!(first_label(&mut reader), Ok(Some(AnchorLabel::Commodities)));
}

#[test]
fn half_tone_edges_do_not_round_a_short_glyph_up_in_either_polarity() {
    const HALF: u32 = 0xff7e_7e7e;
    for (foreground, background) in [(LIGHT, DARK), (DARK, LIGHT)] {
        let image = raster(|x, y| {
            if !stroke(x, y, 8) {
                background
            } else if y == 6 || y == 13 {
                HALF
            } else {
                foreground
            }
        })
        .unwrap();
        let mut reader = Reader {
            text: "SHOP INVENTORY",
            crop: &image,
            corners: REGION,
        };
        assert_eq!(first_label(&mut reader), Ok(Some(AnchorLabel::Commodities)));
    }
}
