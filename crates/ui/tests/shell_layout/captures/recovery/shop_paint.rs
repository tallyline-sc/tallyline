// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source pixels and painted evidence on the corrected shop in the desktop shell.

use crate::Fixture;
use egui::epaint::Mesh;
use egui::{Key, Rect, Role, Shape, TextureId, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::ops::Range;
use tallyline_egui::TypeStyle;
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) const PRICE: [[f64; 2]; 4] =
    [[425.25, 142.5], [514.5, 144.], [513., 155.75], [426., 154.]];
const SHOP: Vec2 = Vec2::new(550., 300.);
const GLYPH_HEIGHT: usize = 7;
const TOLERANCE: f32 = 0.01;

pub(crate) fn raster() -> Result<ImageRaster, String> {
    raster_with_scroll(None)
}

pub(crate) fn raster_with_scroll(thumb: Option<Range<usize>>) -> Result<ImageRaster, String> {
    raster_with_borders(thumb, [94, 95, 259, 260])
}

pub(crate) fn edge_raster(thumb: Range<usize>) -> Result<ImageRaster, String> {
    raster_with_borders(Some(thumb), [124, 125, 289, 290])
}

fn raster_with_borders(
    thumb: Option<Range<usize>>,
    borders: [usize; 4],
) -> Result<ImageRaster, String> {
    const WIDTH: usize = 720;
    const BASE: u32 = 0xff12_3456;
    const INK: u32 = 0xffcc_cccc;
    const RAIL: u32 = 0xff58_6878;
    const SHOP_LEFT: usize = 160;
    const SHOP_TOP: usize = 10;
    const TRACK: Range<usize> = SHOP_TOP + 38..SHOP_TOP + 282;
    const COLUMNS: Range<usize> = SHOP_LEFT + 524..SHOP_LEFT + 538;
    let mut pixels = vec![BASE; WIDTH * 320];
    for (index, row) in pixels.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
        match index {
            0..=8 => row.fill(0xffff_00ff),
            row_index if borders.contains(&row_index) => {
                row.get_mut(185..685).ok_or("short card border")?.fill(INK)
            }
            _ => {}
        }
        if let Some(thumb) = &thumb
            && TRACK.contains(&index)
        {
            let colour = if thumb.contains(&(index - TRACK.start)) {
                INK
            } else {
                RAIL
            };
            row.get_mut(COLUMNS)
                .ok_or("short scroll rail")?
                .fill(colour);
        }
    }
    // The shop starts at (160, 10) and the quantity box at (450, 97) inside it.
    for left in [614, 638, 648, 658] {
        for y in 0..GLYPH_HEIGHT {
            let start = (110 + y) * WIDTH + left;
            let row = pixels.get_mut(start..start + 5).ok_or("short glyph row")?;
            row.fill(INK);
            if y > 0 && y + 1 < GLYPH_HEIGHT {
                row.get_mut(1..4).ok_or("missing glyph centre")?.fill(BASE);
            }
        }
    }
    ImageRaster::new(WIDTH as u32, 320, pixels).map_err(|_| "invalid shop raster".into())
}

pub(crate) fn detail_texture(harness: &Harness<'_, Fixture>) -> Result<TextureId, String> {
    texture(harness, "Field detail")
}

pub(crate) fn texture(harness: &Harness<'_, Fixture>, label: &str) -> Result<TextureId, String> {
    Ok(image(harness, label)?.texture_id)
}

pub(super) fn visible(harness: &Harness<'_, Fixture>) -> Result<(), String> {
    let source = image(harness, "Shop with highlighted field")?;
    let detail = image(harness, "Field detail")?;
    assert_eq!(source.texture_id, detail.texture_id);
    Ok(())
}

pub(super) fn check(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    check_fields(harness, "Price (aUEC/SCU) · 9,200", "Quantity (SCU) · 0")
}

pub(crate) fn check_fields(
    harness: &mut Harness<'_, Fixture>,
    price: &str,
    stock: &str,
) -> Result<(), String> {
    harness.set_size(egui::vec2(1600., 2400.));
    harness.run();
    harness.get_by_label(price).focus();
    harness.run();
    harness.get_by_label_contains("Text height is unclear");
    let overview = image(harness, "Shop with highlighted field")?;
    let texture = overview.texture_id;
    check_outline(harness, overview.calc_bounds())?;
    check_crop(harness, texture, egui::vec2(425., 142.))?;

    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label(stock).is_focused());
    assert!(
        harness
            .query_by_label_contains("Text height is unclear")
            .is_none()
    );
    let quantity = egui::vec2(450., 97.);
    for density in [2., 1.25] {
        harness.set_pixels_per_point(density);
        harness.run();
        assert_eq!(harness.output().pixels_per_point, density);
        let base = check_crop(harness, texture, quantity)?;
        let cap = harness.ctx.fonts_mut(|fonts| {
            let galley =
                fonts.layout_no_wrap("H".into(), TypeStyle::BODY.font_id(), egui::Color32::WHITE);
            (galley.mesh_bounds.height() * density).round()
        });
        assert!(cap > 0.);
        assert!(base * GLYPH_HEIGHT as f32 >= 2. * cap);
        assert!((base - 1.) * (GLYPH_HEIGHT as f32) < 2. * cap);
        super::activate(harness, "Enlarge detail");
        assert_eq!(check_crop(harness, texture, quantity)?, base + 1.);
        super::activate(harness, "Reduce detail");
        assert_eq!(check_crop(harness, texture, quantity)?, base);
    }
    Ok(())
}

fn image<'a>(harness: &'a Harness<'_, Fixture>, label: &str) -> Result<&'a Mesh, String> {
    let frame = harness.get_by_role_and_label(Role::Image, label).rect();
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| {
            let Shape::Mesh(mesh) = &clipped.shape else {
                return None;
            };
            let bounds = mesh.calc_bounds();
            (mesh.texture_id != TextureId::default()
                && bounds.intersects(clipped.clip_rect)
                && bounds.min.distance(frame.min) < 1.)
                .then_some(mesh.as_ref())
        })
        .ok_or_else(|| format!("Missing painted {label} at {frame:?}"))
}

fn check_outline(harness: &Harness<'_, Fixture>, overview: Rect) -> Result<(), String> {
    let expected =
        PRICE.map(|[x, y]| overview.min + egui::vec2(x as f32, y as f32) / SHOP * overview.size());
    let mut strokes = harness.output().shapes.iter().filter_map(|clipped| {
        let Shape::Path(path) = &clipped.shape else {
            return None;
        };
        (path.closed
            && path.points.len() == expected.len()
            && path
                .points
                .iter()
                .zip(expected)
                .all(|(point, corner)| point.distance(corner) < TOLERANCE)
            && overview.contains_rect(clipped.clip_rect))
        .then_some(&path.stroke)
    });
    let backing = strokes
        .next()
        .ok_or("missing clipped backing on the skewed price")?;
    let outline = strokes
        .next()
        .ok_or("missing clipped outline on the skewed price")?;
    assert!(backing.width > outline.width && outline.width > 0.);
    assert_ne!(backing.color, outline.color);
    Ok(())
}

pub(crate) fn check_crop(
    harness: &Harness<'_, Fixture>,
    texture: TextureId,
    origin: Vec2,
) -> Result<f32, String> {
    let mesh = image(harness, "Field detail")?;
    assert_eq!(mesh.texture_id, texture);
    let size = egui::vec2(90., 14.);
    let source = Rect::from_min_size(origin.to_pos2(), size);
    let edges = [
        source.left_top(),
        source.right_top(),
        source.left_bottom(),
        source.right_bottom(),
    ];
    assert_eq!(mesh.vertices.len(), edges.len());
    for (vertex, edge) in mesh.vertices.iter().zip(edges) {
        assert_eq!(vertex.uv, (edge.to_vec2() / SHOP).to_pos2());
    }
    let bounds = mesh.calc_bounds();
    let density = harness.output().pixels_per_point;
    let start = bounds.min.to_vec2() * density;
    assert!((start - start.round()).length() < TOLERANCE);
    let pixels = bounds.size() * density;
    let scale = (pixels.x / size.x).round();
    assert!(scale >= 1. && (pixels - size * scale).length() < TOLERANCE);
    Ok(scale)
}
