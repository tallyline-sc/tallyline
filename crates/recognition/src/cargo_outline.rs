// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded luma probes around a recognised size in decoded raster coordinates.

use crate::panel_tone::{self, Histogram};
use tallyline_shared_kernel::api::model::ImageRaster;

type Point = [f64; 2];

pub(crate) struct ProbeLimit;

pub(crate) struct Outline {
    centre: Point,
    across: Point,
    stroke: Stroke,
    corners: [Point; 4],
    width: f64,
    height: f64,
}

impl Outline {
    pub(crate) fn precedes(&self, next: &Self) -> bool {
        let [dx, dy] = difference(next.centre, self.centre);
        let tolerance = self.height.min(next.height) * 0.5;
        self.stroke == next.stroke
            && comparable(self.height, next.height)
            && comparable(self.width, next.width)
            && [self.across, next.across].into_iter().all(|[x, y]| {
                let offset = (dy * x - dx * y).abs();
                let project = |[u, v]: Point| u * x + v * y;
                let right = self
                    .corners
                    .map(project)
                    .into_iter()
                    .fold(f64::NEG_INFINITY, f64::max);
                let left = next
                    .corners
                    .map(project)
                    .into_iter()
                    .fold(f64::INFINITY, f64::min);
                let cell_span = x.abs() + y.abs();
                (cell_span..=tolerance).contains(&(left - right)) && offset <= tolerance
            })
    }
}

pub(crate) fn comparable(a: f64, b: f64) -> bool {
    const MAX_RATIO: f64 = 1.5;
    a.max(b) <= a.min(b) * MAX_RATIO
}

fn difference([x, y]: Point, [u, v]: Point) -> Point {
    [x - u, y - v]
}

fn midpoint([x, y]: Point, [u, v]: Point) -> Point {
    [(x + u) * 0.5, (y + v) * 0.5]
}

fn along([x, y]: Point, [u, v]: Point, distance: f64) -> Point {
    [x + u * distance, y + v * distance]
}

pub(crate) fn measure(
    image: &ImageRaster,
    [a, b, c, d]: [Point; 4],
    remaining: &mut usize,
    contrast: u8,
) -> Result<Option<Outline>, ProbeLimit> {
    let centre = midpoint(midpoint(a, b), midpoint(c, d));
    let [dx, dy] = difference(midpoint(b, c), midpoint(a, d));
    let width = dx.hypot(dy);
    let [sx, sy] = difference(midpoint(c, d), midpoint(a, b));
    let height = sx.hypot(sy);
    let across = [dx / width, dy / width];
    let down = [sx / height, sy / height];
    let [x, y] = across;
    let [u, v] = down;
    let area = x * v - y * u;
    if area <= 0. {
        return Ok(None);
    }
    let mut probe = Probe {
        image,
        remaining,
        centre,
        height,
        contrast,
    };
    let Some((left, right)) = probe.opposite_edges(across, down)? else {
        return Ok(None);
    };
    let Some((top, bottom)) = probe.opposite_edges(down, across)? else {
        return Ok(None);
    };
    let inside = [a, b, c, d].into_iter().all(|point| {
        let [dx, dy] = difference(point, centre);
        let horizontal = (dx * v - dy * u) / area;
        let vertical = (dy * x - dx * y) / area;
        (-left.radius..=right.radius).contains(&horizontal)
            && (-top.radius..=bottom.radius).contains(&vertical)
    });
    let width = left.radius + right.radius;
    let height = top.radius + bottom.radius;
    if !inside || left.stroke != top.stroke || !comparable(width, height) {
        return Ok(None);
    }
    let point = |dx, dy| along(along(centre, across, dx), down, dy);
    Ok(Some(Outline {
        centre,
        across,
        stroke: left.stroke,
        corners: [
            point(-left.radius, -top.radius),
            point(right.radius, -top.radius),
            point(right.radius, bottom.radius),
            point(-left.radius, bottom.radius),
        ],
        width,
        height,
    }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stroke {
    Bright,
    Dark,
}

struct Edge {
    stroke: Stroke,
    radius: f64,
}

struct Probe<'a> {
    image: &'a ImageRaster,
    remaining: &'a mut usize,
    centre: Point,
    height: f64,
    contrast: u8,
}

impl Probe<'_> {
    fn opposite_edges(
        &mut self,
        normal: Point,
        tangent: Point,
    ) -> Result<Option<(Edge, Edge)>, ProbeLimit> {
        let Some(first) = self.edge(normal.map(|value| -value), tangent)? else {
            return Ok(None);
        };
        let Some(second) = self.edge(normal, tangent)? else {
            return Ok(None);
        };
        Ok(
            (first.stroke == second.stroke && comparable(first.radius, second.radius))
                .then_some((first, second)),
        )
    }

    fn edge(&mut self, normal: Point, tangent: Point) -> Result<Option<Edge>, ProbeLimit> {
        const MIN_RADIUS: f64 = 0.5;
        const MAX_RADIUS: f64 = 1.25;
        const CENTRE_FRACTION: f64 = 0.875;
        const FLANK_FRACTION: f64 = 0.125;
        let start = (self.height * MIN_RADIUS).ceil() as u32;
        let end = (self.height * MAX_RADIUS).floor() as u32;
        let flank = (self.height * FLANK_FRACTION).round().max(1.);
        for step in start..=end {
            let radius = f64::from(step);
            let edge = along(self.centre, normal, radius);
            let span = (radius * CENTRE_FRACTION).floor() as i32;
            let mut bright = 0;
            let mut dark = 0;
            for index in -span..=span {
                let point = along(edge, tangent, f64::from(index));
                let Some(code) = self.sample(point)? else {
                    continue;
                };
                let Some(inner) = self.sample(along(point, normal, -flank))? else {
                    continue;
                };
                let Some(outer) = self.sample(along(point, normal, flank))? else {
                    continue;
                };
                if code.saturating_sub(inner.max(outer)) >= self.contrast {
                    bright += 1;
                } else if inner.min(outer).saturating_sub(code) >= self.contrast {
                    dark += 1;
                }
            }
            let samples = 2 * span + 1;
            const MAX_MISSING_DIVISOR: i32 = 4;
            if bright.max(dark) >= samples - samples / MAX_MISSING_DIVISOR && span > 0 {
                let stroke = if bright > dark {
                    Stroke::Bright
                } else {
                    Stroke::Dark
                };
                return Ok(Some(Edge { radius, stroke }));
            }
        }
        Ok(None)
    }

    fn sample(&mut self, [x, y]: Point) -> Result<Option<u8>, ProbeLimit> {
        *self.remaining = self.remaining.checked_sub(1).ok_or(ProbeLimit)?;
        if !(0.0..f64::from(self.image.width())).contains(&x)
            || !(0.0..f64::from(self.image.height())).contains(&y)
        {
            return Ok(None);
        }
        let offset = y as usize * self.image.width() as usize + x as usize;
        Ok(self.image.argb().get(offset).copied().map(panel_tone::luma))
    }
}

/// Derives the stroke threshold from adjacent horizontal and vertical luma differences.
pub(crate) fn contrast(image: &ImageRaster) -> u8 {
    const GRADIENT_PER_MILLE: u32 = 900;
    const STROKE_DIVISOR: u8 = 2;
    let mut gradients = Histogram::new();
    let width = image.width() as usize;
    let pixels = image.argb();
    let mut prior = &[][..];
    for row in pixels.chunks_exact(width) {
        let mut left = None;
        for (index, &pixel) in row.iter().enumerate() {
            let code = panel_tone::luma(pixel);
            if let Some(previous) = left {
                gradients.observe_code(code.abs_diff(previous));
            }
            if let Some(&above) = prior.get(index) {
                gradients.observe_code(code.abs_diff(panel_tone::luma(above)));
            }
            left = Some(code);
        }
        prior = row;
    }
    gradients
        .percentile(GRADIENT_PER_MILLE)
        .unwrap_or_default()
        .div_ceil(STROKE_DIVISOR)
        .max(1)
}
