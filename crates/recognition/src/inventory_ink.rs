// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conservative cap measurements for upright inventory headings.

use crate::anchor_search::AnchorTile;
use crate::panel_tone::{self, Histogram};
use crate::text_height::GlyphSpan;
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
    let ink = classify(crop)?;
    let width = crop.width() as usize;
    let mut mask: Vec<bool> = crop.argb().iter().copied().map(ink).collect();
    let mut stack = Vec::new();
    let mut groups = 0;
    let mut shaped = 0;
    let mut previous_end = None;
    let mut minimum = CapHeight {
        window: f64::INFINITY,
        source: f64::INFINITY,
    };
    for x in 0..width {
        for seed in (x..mask.len()).step_by(width) {
            if !*mask.get(seed)? {
                continue;
            }
            groups += 1;
            if groups > letters || previous_end.is_some_and(|end| x <= end) {
                return None;
            }
            let glyph = component(&mut mask, &mut stack, seed, width)?;
            previous_end = Some(glyph.end);
            shaped += usize::from(glyph.has_background);
            let [dx, dy] = glyph.span.projected_delta(&transform);
            if !dx.is_finite() || !dy.is_finite() || dy == 0. && dx == 0. {
                return None;
            }
            minimum.window = minimum.window.min(dx.hypot(dy));
            minimum.source = minimum.source.min((sx * dx).hypot(sy * dy));
        }
    }
    (groups == letters && shaped > groups / 2).then_some(minimum)
}

fn upright_map(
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

fn classify(crop: &ImageRaster) -> Option<impl Fn(u32) -> bool> {
    let mut histogram = Histogram::new();
    for &pixel in crop.argb() {
        histogram.observe(pixel);
    }
    let low = histogram.percentile(DARK_PER_MILLE)?;
    let high = histogram.percentile(LIGHT_PER_MILLE)?;
    if high - low < 2 {
        return None;
    }
    let threshold = u16::from(low) + u16::from(high);
    let side = move |pixel| (2 * u16::from(panel_tone::luma(pixel))).cmp(&threshold);
    let background = side(*crop.argb().first()?);
    if background.is_eq() {
        return None;
    }
    Some(move |pixel| side(pixel) == background.reverse())
}

struct Extent {
    span: GlyphSpan,
    end: usize,
    has_background: bool,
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
        top = top.min(y);
        bottom = bottom.max(y);
        for centre in [index - width, index, index + width] {
            for neighbour in centre - 1..=centre + 1 {
                if std::mem::take(mask.get_mut(neighbour)?) {
                    stack.push(neighbour);
                }
            }
        }
    }
    Some(Extent {
        span: GlyphSpan {
            x: (left + right) as f64 / 2.,
            top: top as f64 - 0.5,
            bottom: bottom as f64 + 0.5,
        },
        end: right + 1,
        has_background: pixels < (right + 1 - left) * (bottom + 1 - top),
    })
}
