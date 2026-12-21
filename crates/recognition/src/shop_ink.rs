// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Physical digit heights in the masked shop raster for the review strip.

use crate::inventory_ink;
use crate::numeric_reading::MAX_NUMBER_BYTES;
use crate::text_line;
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) const MAX_FIELD_PIXELS: usize = 65_536;

/// Returns the shortest separated digit in an isolated, literal numeric line.
pub(crate) fn digit_height(
    raster: &ImageRaster,
    corners: [[f64; 2]; 4],
    spelling: &str,
) -> Option<u32> {
    let mut characters = visible_characters(spelling)?;
    let (width, pixels) = inside(raster, corners)?;
    let mut minimum = None;
    let mut common = f64::NEG_INFINITY..f64::INFINITY;
    let mut separator_top = f64::INFINITY;
    inventory_ink::visit_glyphs(width, pixels, characters.clone().count(), |glyph| {
        let character = characters.next()?;
        let span = glyph.span();
        if matches!(character, ',' | '.') {
            separator_top = separator_top.min(span.top);
            return Some(());
        }
        if !glyph.has_background {
            return None;
        }
        common.start = common.start.max(span.top);
        common.end = common.end.min(span.bottom);
        if character.is_ascii_digit() {
            if !glyph.supported_edges {
                return None;
            }
            let height = (span.bottom - span.top) as u32;
            minimum = Some(minimum.map_or(height, |previous: u32| previous.min(height)));
        }
        Some(())
    })?;
    if common.is_empty() || separator_top < common.start.midpoint(common.end) {
        return None;
    }
    minimum
}

fn visible_characters(spelling: &str) -> Option<impl Iterator<Item = char> + Clone + '_> {
    if spelling.len() > MAX_NUMBER_BYTES {
        return None;
    }
    let body = if let Some(price) = spelling.strip_suffix("/SCU") {
        price.strip_prefix('¤')?
    } else {
        spelling.strip_suffix("SCU")?
    };
    body.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b',' | b'.' | b' '))
        .then(|| spelling.chars().filter(|&ch| ch != ' '))
}

/// Selects whole pixels from the intersection of the four inward edge limits.
fn inside(
    raster: &ImageRaster,
    corners: [[f64; 2]; 4],
) -> Option<(usize, impl Iterator<Item = u32> + Clone + '_)> {
    if !text_line::valid_corners(corners, [raster.width(), raster.height()]) {
        return None;
    }
    let [[ax, ay], [bx, by], [cx, cy], [dx, dy]] = corners;
    let left = ax.max(dx).ceil() as usize;
    let right = bx.min(cx).floor() as usize;
    let top = ay.max(by).ceil() as usize;
    let bottom = dy.min(cy).floor() as usize;
    let width = right.checked_sub(left)?;
    let height = bottom.checked_sub(top)?;
    if width <= height || height == 0 || width.checked_mul(height)? > MAX_FIELD_PIXELS {
        return None;
    }
    let stride = raster.width() as usize;
    let rows = raster.argb().get(top * stride..bottom * stride)?;
    let pixels = rows
        .chunks_exact(stride)
        .flat_map(move |row| row.iter().skip(left).take(width).copied());
    Some((width, pixels))
}
