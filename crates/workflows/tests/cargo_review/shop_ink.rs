// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Digit ink in a manually rectified shop with a masked header.

use super::{
    GeometryProvenance, ImageRaster, LayoutRefusal, PanelGeometry, PanelLimits, ShopDetector,
    ShopLines, SuppliedPanels, api, fixture, recognition,
};

pub(crate) struct Numbers(pub(crate) &'static str);

pub(crate) fn page(
    intervals: &[(usize, usize)],
    heading: &'static str,
) -> Result<api::model::ShopPreview, String> {
    let panels = panels(tracked(intervals)?)?;
    api::read_shop_preview(&panels, &fixture::snapshot()?, &mut Numbers(heading))
        .ok_or_else(|| "no page".into())
}

pub(crate) fn source_raster(interval: (usize, usize)) -> Result<ImageRaster, String> {
    ImageRaster::new(720, 320, tracked(&[interval])?).map_err(|_| "shop raster".into())
}

pub(crate) fn captured(
    seed: u8,
    interval: (usize, usize),
    heading: &'static str,
    snapshot: &tallyline_reference_data::api::model::ReferenceSnapshot,
) -> Result<
    (
        std::sync::Arc<api::model::PreparedPanels>,
        api::model::ShopPreview,
    ),
    String,
> {
    use std::sync::Arc;

    let raster = source_raster(interval)?;
    let panels = Arc::new(
        api::model::ManualPanels::new(
            [[160, 10], [710, 10], [710, 310], [160, 310]],
            [[10, 50], [135, 50], [135, 75], [10, 75]],
            9,
        )
        .preview(&raster)
        .map_err(|_| "invalid correction")?,
    );
    let preview = api::model::ShopPreview::read_capture(
        fixture::capture(seed),
        Arc::clone(&panels),
        snapshot,
        &mut Numbers(heading),
    )
    .ok_or("no captured page")?;
    Ok((panels, preview))
}

impl ShopDetector for Numbers {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        assert!(!shop.argb().contains(&0xffff_00ff));
        for (text, x, y) in [
            if self.0 == "SHOP QUANTITY" {
                (self.0, 330., 115.)
            } else {
                (self.0, 20., 46.)
            },
            ("IRON", 110., 97.),
            ("0 SCU", 450., 97.),
            ("¤2,800/SCU", 425., 142.),
        ] {
            lines.observe(
                text,
                [[x, y], [x + 90., y], [x + 90., y + 14.], [x, y + 14.]],
            )?;
        }
        Ok(())
    }
}

struct EdgeName(&'static str, f64);

impl ShopDetector for EdgeName {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        for (text, x, y) in [
            ("IN STOCK x", 20., 46.),
            (self.0, 110., self.1),
            ("0 SCU", 450., 127.),
            ("¤2,800/SCU", 425., 172.),
        ] {
            lines.observe(
                text,
                [[x, y], [x + 90., y], [x + 90., y + 14.], [x, y + 14.]],
            )?;
        }
        Ok(())
    }
}

pub(crate) fn edge_page(name: &'static str, y: f64) -> Result<api::model::ShopPreview, String> {
    let mut pixels = vec![0xff12_3456; WIDTH * 320];
    borders(&mut pixels, &[124, 125, 289, 290])?;
    api::read_shop_preview(
        &panels(pixels)?,
        &fixture::snapshot()?,
        &mut EdgeName(name, y),
    )
    .ok_or_else(|| "no edge page".into())
}

#[test]
fn the_margin_can_hide_every_row_without_losing_the_shop_heading() -> Result<(), String> {
    let edge = edge_page("IRON", 127.)?;
    assert!(edge.candidates().is_empty());
    assert!(edge.reading().is_some());
    Ok(())
}

pub(crate) fn bottom_page(tail: Option<&'static str>) -> Result<api::model::ShopPreview, String> {
    bottom_preview("GOLD", 110., tail)
}

pub(crate) fn bottom_preview(
    label: &'static str,
    left: f64,
    tail: Option<&'static str>,
) -> Result<api::model::ShopPreview, String> {
    struct Bottom(&'static str, f64, Option<&'static str>);
    impl ShopDetector for Bottom {
        fn read_shop(
            &mut self,
            shop: &ImageRaster,
            lines: &mut ShopLines<'_>,
        ) -> Result<(), LayoutRefusal> {
            Numbers("IN STOCK x").read_shop(shop, lines)?;
            let left = self.1;
            lines.observe(
                self.0,
                [[left, 263.], [180., 263.], [180., 275.], [left, 275.]],
            )?;
            if let Some(tail) = self.2 {
                lines.observe(
                    tail,
                    [[110., 276.], [180., 276.], [180., 291.], [110., 291.]],
                )?;
            }
            Ok(())
        }
    }
    let mut pixels = tracked(&[(38, 160)])?;
    borders(&mut pixels, &[269, 270])?;
    api::read_shop_preview(
        &panels(pixels)?,
        &fixture::snapshot()?,
        &mut Bottom(label, left, tail),
    )
    .ok_or_else(|| "no bottom preview".into())
}

const WIDTH: usize = 720;
const INK: u32 = 0xffcc_cccc;

fn borders(pixels: &mut [u32], rows: &[usize]) -> Result<(), String> {
    for &row in rows {
        pixels
            .get_mut(row * WIDTH + 185..row * WIDTH + 685)
            .ok_or("short border")?
            .fill(INK);
    }
    Ok(())
}

fn draw(pixels: &mut [u32], x: usize, y: usize, glyphs: &[&str]) -> Result<(), String> {
    for (dy, row) in glyphs.iter().enumerate() {
        for (dx, pixel) in row.bytes().enumerate() {
            if pixel == b'#' {
                *pixels
                    .get_mut((y + 10 + dy) * WIDTH + 160 + x + dx)
                    .ok_or("glyph outside shop")? = INK;
            }
        }
    }
    Ok(())
}

fn shop() -> Result<Vec<u32>, String> {
    let mut pixels = vec![0xff12_3456; WIDTH * 320];
    pixels
        .get_mut(..WIDTH * 9)
        .ok_or("short header")?
        .fill(0xffff_00ff);
    borders(&mut pixels, &[94, 95, 259, 260])?;
    let unit = [
        "#####  #####  #   #",
        "#      #      #   #",
        "#      #      #   #",
        "#####  #      #   #",
        "    #  #      #   #",
        "    #  #      #   #",
        "#####  #####  #####",
    ];
    draw(&mut pixels, 499, 100, &unit)?;
    draw(&mut pixels, 486, 146, &unit)?;
    draw(
        &mut pixels,
        476,
        100,
        &[
            "#####", "#   #", "#   #", "#   #", "#   #", "#   #", "#####",
        ],
    )?;
    draw(
        &mut pixels,
        438,
        144,
        &[
            "       #####     #####  #####  #####",
            "#   #      #     #   #  #   #  #   #      #",
            " ###       #     #   #  #   #  #   #     #",
            " # #       #     #   #  #   #  #   #     #",
            " ###   #####     #####  #   #  #   #    #",
            "#   #  #         #   #  #   #  #   #    #",
            "       #         #   #  #   #  #   #   #",
            "       #         #   #  #   #  #   #   #",
            "       #####  #  #####  #####  #####",
            "             #",
        ],
    )?;
    Ok(pixels)
}

fn panels(pixels: Vec<u32>) -> Result<recognition::model::PreparedPanels, String> {
    let raster = ImageRaster::new(720, 320, pixels).map_err(|_| "invalid shop raster")?;
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[160., 10.], [710., 10.], [710., 310.], [160., 310.]],
            output: [550, 300],
        },
        location: PanelGeometry {
            corners: [[10., 50.], [135., 50.], [135., 75.], [10., 75.]],
            output: [125, 25],
        },
        header: [[0., 0.], [720., 0.], [720., 9.], [0., 9.]],
        provenance: GeometryProvenance::Manual,
    };
    recognition::prepare_panels(&raster, &supplied, PanelLimits::default())
        .map_err(|_| "invalid shop panels".into())
}

fn tracked(intervals: &[(usize, usize)]) -> Result<Vec<u32>, String> {
    let mut pixels = shop()?;
    for y in 38..282 {
        let start = (y + 10) * WIDTH + 160 + 524;
        let bright = intervals.iter().any(|&(from, to)| (from..to).contains(&y));
        pixels
            .get_mut(start..start + 14)
            .ok_or("short rail")?
            .fill(if bright { INK } else { 0xff58_6878 });
    }
    Ok(pixels)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11__saved_scroll_replays_header_contact_and_skew_without_an_original() -> Result<(), String>
{
    let source = source_raster((99, 221))?;
    let snapshot = fixture::snapshot()?;
    let location = [[10, 50], [135, 50], [135, 75], [10, 75]];
    for (offset, header) in [(0, 8), (0, 15), (1, 15), (0, 47)] {
        let geometry = api::model::ManualPanels::new(
            [[160, 10 + offset], [710, 10], [710, 310], [160, 310]],
            location,
            header,
        );
        let prepared = geometry
            .preview(&source)
            .map_err(|error| format!("{error:?}"))?;
        let saved = prepared.source_geometry().ok_or("geometry")?;
        let measured = saved
            .saved_scroll(prepared.shop().raster().clone())
            .map_err(|error| format!("{error:?}"))?;
        if header == 47 {
            assert!(measured.is_none());
        } else {
            let preview = api::read_shop_preview(&prepared, &snapshot, &mut Numbers("IN STOCK x"))
                .ok_or("preview")?;
            assert!(preview.thumb().is_some());
            assert_eq!(measured, preview.thumb());
        }
        assert!(
            saved
                .saved_scroll(prepared.location().raster().clone())
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn the_thumb_must_be_one_bounded_run_on_a_distinct_track() -> Result<(), String> {
    let snapshot = fixture::snapshot()?;
    let measure = |pixels| -> Result<_, String> {
        let preview =
            api::read_shop_preview(&panels(pixels)?, &snapshot, &mut Numbers("IN STOCK x"))
                .ok_or("missing shop")?;
        Ok(preview.thumb().map(|thumb| thumb.interval()))
    };
    for start in [38, 99, 160] {
        let top = u32::try_from(start - 38).unwrap();
        assert_eq!(
            measure(tracked(&[(start, start + 122)])?)?,
            Some([top, top + 122, 244])
        );
    }
    assert_eq!(measure(shop()?)?, None);
    assert_eq!(measure(tracked(&[])?)?, None);
    assert_eq!(measure(tracked(&[(38, 282)])?)?, None);
    assert_eq!(measure(tracked(&[(38, 100), (200, 282)])?)?, None);
    Ok(())
}

fn preview(pixels: Vec<u32>) -> Result<Vec<api::model::ShopPreviewRow>, String> {
    let panels = panels(pixels)?;
    api::preview_shop(&panels, &fixture::snapshot()?, &mut Numbers("IN STOCK x"))
        .ok_or_else(|| "no shop preview".into())
}

#[test]
fn digit_height_excludes_box_padding_currency_group_separator_and_units() -> Result<(), String> {
    let rows = preview(shop()?)?;
    assert_eq!(rows[0].quantity.regions[0].digit_height(), Some(7));
    assert_eq!(rows[0].price.regions[0].digit_height(), Some(9));
    Ok(())
}

#[test]
fn uncertain_ink_leaves_the_reading_visible_without_claiming_a_digit_height() -> Result<(), String>
{
    let mut spur = shop()?;
    draw(&mut spur, 478, 98, &["#", "#"])?;
    let mut touching = shop()?;
    draw(&mut touching, 481, 100, &["##################"])?;
    let mut clipped = shop()?;
    draw(&mut clipped, 476, 97, &["#####", "#   #", "#   #"])?;
    let mut solid = shop()?;
    draw(&mut solid, 476, 100, &["#####"; 7])?;
    let mut blank = shop()?;
    for row in 107..121 {
        blank[row * WIDTH + 610..row * WIDTH + 700].fill(0xff12_3456);
    }
    for (reason, pixels) in [
        ("spur", spur),
        ("touching", touching),
        ("clipped", clipped),
        ("solid", solid),
        ("blank", blank),
    ] {
        let rows = preview(pixels)?;
        assert_eq!(rows[0].quantity.value, Ok("0".parse().unwrap()), "{reason}");
        assert_eq!(rows[0].quantity.regions[0].digit_height(), None, "{reason}");
        assert_eq!(rows[0].price.regions[0].digit_height(), Some(9), "{reason}");
    }
    Ok(())
}
