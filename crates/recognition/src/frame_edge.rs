// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local raster gradients and line fits around predicted panel edges.

use crate::panel_tone::{self, Histogram};
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) const PROBES: u32 = 32;
const MAX_RADIUS: u32 = 512;
pub(crate) const PEAK_PER_MILLE: u32 = 500;
const MAX_SPAN: u32 = 4096;
pub(crate) const RESIDUAL_FRACTION: f64 = 0.0075;

/// The varying coordinate is slope times the scan coordinate plus intercept.
pub(crate) struct Line {
    slope: f64,
    intercept: f64,
}

impl Line {
    pub(crate) fn at(&self, along: f64) -> f64 {
        along * self.slope + self.intercept
    }

    pub(crate) fn cross(&self, horizontal: &Self) -> [f64; 2] {
        let x = (self.intercept + self.slope * horizontal.intercept)
            / (1. - self.slope * horizontal.slope);
        [x, horizontal.at(x)]
    }
}

/// Position and local scan direction of one predicted edge.
#[derive(Clone, Copy)]
pub(crate) struct Band {
    pub(crate) start: f64,
    pub(crate) span: f64,
    pub(crate) centre: f64,
    pub(crate) slope: f64,
    pub(crate) radius: f64,
    pub(crate) reference: f64,
}

impl Band {
    fn bounds(&self, along: u32, depth: u32) -> Option<(u32, u32)> {
        let centre = self.centre + self.slope * (f64::from(along) + 0.5 - self.start);
        let first = ((centre - self.radius).ceil().max(1.) as u32).min(depth);
        let last = ((centre + self.radius).floor() as u32).min(depth.checked_sub(1)?);
        (first <= last).then_some((first, last))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn coordinates<T>(self, along: T, across: T) -> [T; 2] {
        match self {
            Self::Horizontal => [along, across],
            Self::Vertical => [across, along],
        }
    }

    pub(crate) fn fit(self, image: &ImageRaster, band: Band) -> Option<Line> {
        let Band {
            start,
            span,
            radius,
            reference,
            ..
        } = band;
        let [length, depth] = self.coordinates(image.width(), image.height());
        if radius.ceil() > f64::from(MAX_RADIUS) || !(0.0..=f64::from(MAX_SPAN)).contains(&span) {
            return None;
        }
        let probes = PROBES.min(span.floor() as u32);
        let residual = reference * RESIDUAL_FRACTION;
        let mut peaks = Histogram::new();
        let mut strips = Vec::new();
        for index in 0..probes {
            let at = start + span * (f64::from(index) + 0.5) / f64::from(probes);
            if !(0.0..f64::from(length)).contains(&at) {
                continue;
            }
            let along = at.floor() as u32;
            let Some((first, last)) = band.bounds(along, depth) else {
                continue;
            };
            let mut strip = Vec::with_capacity((last - first + 2) as usize);
            for across in first - 1..=last {
                strip.push(self.sample(image, along, across)?);
            }
            peaks.observe_code(strip.array_windows().map(|&[a, b]| a.abs_diff(b)).max()?);
            strips.push((f64::from(along) + 0.5, first, strip));
        }
        let threshold = peaks.percentile(PEAK_PER_MILLE)?.div_ceil(2);
        if threshold == 0 {
            return None;
        }
        let points = strips.iter().filter_map(|(at, first, strip)| {
            unique_edge(*first, strip, threshold, 2. * residual).map(|edge| (*at, edge.centre))
        });
        let line = fit_line(points, start, span, probes, residual)?;
        self.supported(image, &line, start, span, threshold, residual)
            .then_some(line)
    }

    fn sample(self, image: &ImageRaster, along: u32, across: u32) -> Option<u8> {
        let [x, y] = self.coordinates(along, across);
        if x >= image.width() || y >= image.height() {
            return None;
        }
        let offset = y as usize * image.width() as usize + x as usize;
        image.argb().get(offset).copied().map(panel_tone::luma)
    }

    fn supported(
        self,
        image: &ImageRaster,
        line: &Line,
        start: f64,
        span: f64,
        threshold: u8,
        residual: f64,
    ) -> bool {
        let count = span.floor() as u32;
        let mut support = 0;
        for index in 0..count {
            let at = start + f64::from(index);
            if at < 0. {
                continue;
            }
            let along = at.floor() as u32;
            let position = line.at(f64::from(along) + 0.5);
            let first = (position - residual).round().max(1.) as u32;
            let last = (position + residual).round() as u32;
            if (first..=last).any(|across| {
                self.sample(image, along, across - 1)
                    .zip(self.sample(image, along, across))
                    .is_some_and(|(previous, value)| value.abs_diff(previous) >= threshold)
            }) {
                support += 1;
            }
        }
        support * 4 >= count * 3
    }
}

pub(crate) struct Edge {
    pub(crate) centre: f64,
    pub(crate) stroke: Option<Stroke>,
}

pub(crate) struct Stroke {
    first: u32,
    end: u32,
    rising: bool,
}

impl Stroke {
    pub(crate) fn touches(&self, adjacent: &Self) -> bool {
        self.rising == adjacent.rising && self.first <= adjacent.end && adjacent.first <= self.end
    }
}

fn unique_edge(first: u32, strip: &[u8], threshold: u8, stroke_span: f64) -> Option<Edge> {
    let separation = threshold.div_ceil(2);
    let candidates = (first..)
        .zip(strip.array_windows())
        .filter_map(|(x, &[a, b])| {
            let strength = a.abs_diff(b);
            (strength >= separation).then_some((x, b > a, strength))
        });
    single_edge(candidates, threshold, stroke_span)
}

/// Fits one edge or one stroke while preserving the strongest individual gradient.
pub(crate) fn single_edge(
    mut candidates: impl Iterator<Item = (u32, bool, u8)>,
    threshold: u8,
    stroke_span: f64,
) -> Option<Edge> {
    let (edge, rising, mut peak) = candidates.next()?;
    let mut end = edge;
    let mut reversed = false;
    for (x, direction, strength) in candidates {
        if direction == rising {
            if reversed || x != end + 1 {
                return None;
            }
        } else if reversed && x != end + 1 {
            return None;
        } else {
            reversed = true;
        }
        end = x;
        peak = peak.max(strength);
    }
    (peak >= threshold && f64::from(end - edge) <= stroke_span.ceil()).then_some(Edge {
        centre: f64::midpoint(f64::from(edge), f64::from(end)),
        stroke: reversed.then_some(Stroke {
            first: edge,
            end,
            rising,
        }),
    })
}

pub(crate) fn fit_line(
    points: impl Iterator<Item = (f64, f64)>,
    start: f64,
    span: f64,
    probes: u32,
    residual: f64,
) -> Option<Line> {
    let mut support: Vec<_> = points.collect();
    let mut slopes = Vec::new();
    for (index, &(x, y)) in support.iter().enumerate() {
        for &(u, v) in support.iter().skip(index + 1) {
            if u - x >= span / 4. {
                slopes.push((v - y) / (u - x));
            }
        }
    }
    let initial_slope = median(&mut slopes)?;
    let mut offsets: Vec<_> = support
        .iter()
        .map(|&(x, y)| y - initial_slope * x)
        .collect();
    let initial_intercept = median(&mut offsets)?;
    let within_cell = residual + 0.5;
    support.retain(|&(x, y)| (initial_slope * x + initial_intercept - y).abs() <= within_cell);
    least_squares(&support, start, span, probes, within_cell)
}

fn median(values: &mut [f64]) -> Option<f64> {
    values.sort_unstable_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

fn least_squares(
    points: &[(f64, f64)],
    start: f64,
    span: f64,
    probes: u32,
    residual: f64,
) -> Option<Line> {
    let count = u32::try_from(points.len()).ok()?;
    if count * 4 < probes * 3
        || points.first()?.0 > start + span / 8.
        || points.last()?.0 < start + span * 7. / 8.
    {
        return None;
    }
    let mean_x = points.iter().map(|p| p.0).sum::<f64>() / f64::from(count);
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / f64::from(count);
    let mut covariance = 0.;
    let mut variance = 0.;
    for &(x, y) in points {
        covariance += (x - mean_x) * (y - mean_y);
        variance += (x - mean_x).powi(2);
    }
    let slope = covariance / variance;
    let intercept = mean_y - slope * mean_x;
    points
        .iter()
        .all(|&(x, y)| (slope * x + intercept - y).abs() <= residual)
        .then_some(Line { slope, intercept })
}
