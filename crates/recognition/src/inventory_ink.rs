// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Isolated ink components and cap measurements for upright inventory headings.

use crate::anchor_search::AnchorTile;
use crate::panel_tone::{self, Histogram};
use crate::text_height::GlyphSpan;
use std::ops::Range;
use tallyline_shared_kernel::api::model::{ImageRaster, ProjectiveMap};

const DARK_PER_MILLE: u32 = 50;
const LIGHT_PER_MILLE: u32 = 950;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CapHeight {
    pub(crate) window: f64,
    pub(crate) source: f64,
}

pub(crate) fn measure(
    crop: &ImageRaster,
    corners: [[f64; 2]; 4],
    tile: &AnchorTile,
    letters: usize,
) -> Option<CapHeight> {
    let transform = upright_map(crop, corners, tile.dimensions())?;
    let [sx, sy] = tile.source_scale();
    let mut shaped = 0;
    let mut minimum = CapHeight {
        window: f64::INFINITY,
        source: f64::INFINITY,
    };
    visit_glyphs(
        crop.width() as usize,
        crop.argb().iter().copied(),
        letters,
        |glyph| {
            shaped += usize::from(glyph.has_background);
            let [dx, dy] = glyph.span().projected_delta(&transform);
            if !dx.is_finite() || !dy.is_finite() || dy == 0. && dx == 0. {
                return None;
            }
            minimum.window = minimum.window.min(dx.hypot(dy));
            minimum.source = minimum.source.min((sx * dx).hypot(sy * dy));
            Some(())
        },
    )?;
    (shaped > letters / 2).then_some(minimum)
}

/// Visits exactly one separated component per visible character in column order.
pub(crate) fn visit_glyphs(
    width: usize,
    pixels: impl Iterator<Item = u32> + Clone,
    expected: usize,
    mut visit: impl FnMut(Extent) -> Option<()>,
) -> Option<()> {
    let ink = classify(pixels.clone())?;
    let mut mask: Vec<bool> = pixels.map(ink).collect();
    let mut stack = Vec::new();
    let mut groups = 0;
    let mut previous_end = None;
    for x in 0..width {
        for seed in (x..mask.len()).step_by(width) {
            if !*mask.get(seed)? {
                continue;
            }
            groups += 1;
            if groups > expected || previous_end.is_some_and(|end| x <= end) {
                return None;
            }
            let glyph = component(&mut mask, &mut stack, seed, width)?;
            previous_end = Some(glyph.columns.end);
            visit(glyph)?;
        }
    }
    (groups == expected).then_some(())
}

pub(crate) fn upright_map(
    crop: &ImageRaster,
    corners: [[f64; 2]; 4],
    window: [u32; 2],
) -> Option<ProjectiveMap> {
    let [a, b, c, d] = corners;
    let distance = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let width = distance(a, b).max(distance(c, d)).floor();
    let height = distance(a, d).max(distance(b, c)).floor();
    let horizontal = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() > (p[1] - q[1]).abs();
    if width <= height
        || a[0] >= b[0]
        || d[0] >= c[0]
        || !horizontal(a, b)
        || !horizontal(d, c)
        || horizontal(a, d)
        || horizontal(b, c)
        || width != f64::from(crop.width())
        || height != f64::from(crop.height())
    {
        return None;
    }
    ProjectiveMap::new(corners, window, [crop.width(), crop.height()]).ok()
}

pub(crate) fn classify(pixels: impl Iterator<Item = u32> + Clone) -> Option<impl Fn(u32) -> bool> {
    let first = pixels.clone().next()?;
    let mut histogram = Histogram::new();
    for pixel in pixels {
        histogram.observe(pixel);
    }
    let low = histogram.percentile(DARK_PER_MILLE)?;
    let high = histogram.percentile(LIGHT_PER_MILLE)?;
    if high - low < 2 {
        return None;
    }
    let threshold = u16::from(low) + u16::from(high);
    let side = move |pixel| (2 * u16::from(panel_tone::luma(pixel))).cmp(&threshold);
    let background = side(first);
    if background.is_eq() {
        return None;
    }
    Some(move |pixel| side(pixel) == background.reverse())
}

/// Requires two unclipped, eight-connected glyphs with clear space between and after them.
pub(crate) fn leading_pair(width: usize, ink: impl Iterator<Item = bool>) -> Option<[Extent; 2]> {
    let mut mask: Vec<bool> = ink.collect();
    let mut stack = Vec::new();
    let mut column = 0;
    let mut next = || {
        let occupied = |&index: &usize| mask.get(index).copied().unwrap_or(false);
        let seed = (column..width).find_map(|x| (x..mask.len()).step_by(width).find(occupied))?;
        let glyph = component(&mut mask, &mut stack, seed, width)?;
        let end = glyph.columns.end;
        for x in glyph.columns.start..=end {
            if (x..mask.len())
                .step_by(width)
                .any(|i| mask.get(i) == Some(&true))
            {
                return None;
            }
        }
        column = end + 1;
        Some(glyph)
    };
    Some([next()?, next()?])
}

pub(crate) struct Extent {
    pub(crate) columns: Range<usize>,
    pub(crate) rows: Range<usize>,
    pub(crate) has_background: bool,
    /// Both extreme rows have ink in more than one column.
    pub(crate) supported_edges: bool,
}

impl Extent {
    pub(crate) fn span(&self) -> GlyphSpan {
        GlyphSpan {
            x: (self.columns.start + self.columns.end - 1) as f64 / 2.,
            top: self.rows.start as f64 - 0.5,
            bottom: self.rows.end as f64 - 0.5,
        }
    }
}

/// Consumes the eight-connected component at its leftmost column, rejecting clipped ink.
fn component(
    mask: &mut [bool],
    stack: &mut Vec<usize>,
    seed: usize,
    width: usize,
) -> Option<Extent> {
    const MAX_GLYPH_PIXELS: usize = 16_384;
    let left = seed % width;
    let mut right = left;
    let mut top = seed / width;
    let mut bottom = top;
    let mut top_pixels = 0;
    let mut bottom_pixels = 0;
    let mut pixels = 0;
    stack.push(seed);
    *mask.get_mut(seed)? = false;
    while let Some(index) = stack.pop() {
        let x = index % width;
        let y = index / width;
        if x == 0 || x + 1 == width || y == 0 || index + width >= mask.len() {
            return None;
        }
        pixels += 1;
        if pixels > MAX_GLYPH_PIXELS {
            return None;
        }
        right = right.max(x);
        if y < top {
            top = y;
            top_pixels = 0;
        }
        if y > bottom {
            bottom = y;
            bottom_pixels = 0;
        }
        top_pixels += usize::from(y == top);
        bottom_pixels += usize::from(y == bottom);
        for centre in [index - width, index, index + width] {
            for neighbour in centre - 1..=centre + 1 {
                if std::mem::take(mask.get_mut(neighbour)?) {
                    stack.push(neighbour);
                }
            }
        }
    }
    Some(Extent {
        columns: left..right + 1,
        rows: top..bottom + 1,
        has_background: pixels < (right + 1 - left) * (bottom + 1 - top),
        supported_edges: top_pixels > 1 && bottom_pixels > 1,
    })
}
