// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Border evidence from a single rectified shop panel.

use crate::card_layout::{self, CaptureLayout, CardBorder, CardGeometry, ListViewport};
use crate::frame_edge::{self, Edge};
use crate::layout_refusal::LayoutRefusal;
use crate::panel_geometry::{PreparedPanel, PreparedPanels};
use crate::panel_tone::Histogram;

const MAX_BORDER_SAMPLES: u64 = 16_777_216;
const MAX_RADIUS_PER_MILLE: u16 = 100;
const MAX_GAP_DIVISOR: u32 = 8;

/// Measures both borders of each proposed card in this shop viewport.
/// The search radius is 1 to 100 thousandths of the working width. Both inputs are estimates.
///
/// # Errors
/// Refuses invalid geometry or radii, more than 128 proposals, insufficient memory,
/// or a worst-case scan of more than 16,777,216 samples across all proposed borders.
pub fn measure_card_borders(
    panels: &PreparedPanels<impl Copy>,
    viewport: ListViewport,
    proposals: &[CardGeometry<'_>],
    radius_per_mille: u16,
) -> Result<CaptureLayout, LayoutRefusal> {
    let measured = measure_outlines(panels.shop(), viewport, proposals, radius_per_mille)?;
    card_layout::assess_layout(panels, viewport, &measured)
}

pub(crate) fn measure_outlines<'a>(
    shop: &PreparedPanel,
    viewport: ListViewport,
    proposals: &[CardGeometry<'a>],
    radius_per_mille: u16,
) -> Result<Vec<CardGeometry<'a>>, LayoutRefusal> {
    viewport.validate(shop.raster().height(), proposals.len())?;
    if !(1..=MAX_RADIUS_PER_MILLE).contains(&radius_per_mille) {
        return Err(LayoutRefusal::Card);
    }
    if proposals.is_empty() {
        return Ok(Vec::new());
    }
    let search = BorderSearch::new(shop, viewport, proposals.len(), radius_per_mille)?;
    let mut measured = Vec::with_capacity(proposals.len());
    for (index, candidate) in proposals.iter().enumerate() {
        let [left, right] = candidate.heights()?;
        let border = |edge: CardBorder| {
            if left.min(right) <= 2. * search.radius {
                return CardBorder::Estimated(edge.ends());
            }
            search.verify(edge.ends(), index, proposals)
        };
        measured.push(CardGeometry {
            top: border(candidate.top),
            bottom: border(candidate.bottom),
            name: candidate.name.clone(),
            price_digits: candidate.price_digits,
        });
    }
    Ok(measured)
}

fn intersects_band([a, b]: [f64; 2], [c, d]: [f64; 2], radius: f64) -> bool {
    !((a - c > radius && b - d > radius) || (c - a > radius && d - b > radius))
}

/// Two adjacent weak gradients can support a monotone flank, but cannot supply the peak.
fn card_edge(first: u32, strip: &[u8], threshold: u8, span: f64) -> Option<Edge> {
    let separation = threshold.div_ceil(2);
    let joins = |a: u8, b: u8, c: u8| {
        ((a < b && b < c) || (a > b && b > c))
            && a.abs_diff(b) < separation
            && b.abs_diff(c) < separation
            && a.abs_diff(c) >= separation
    };
    let candidates =
        (first..)
            .zip(strip.array_windows().enumerate())
            .filter_map(|(x, (index, &[a, b]))| {
                let strength = a.abs_diff(b);
                let supported = strength >= separation
                    || index
                        .checked_sub(1)
                        .and_then(|i| strip.get(i))
                        .is_some_and(|&prev| joins(prev, a, b))
                    || strip.get(index + 2).is_some_and(|&next| joins(a, b, next));
                supported.then_some((x, b > a, strength))
            });
    frame_edge::single_edge(candidates, threshold, span)
}

fn stretched(shop: &PreparedPanel) -> Result<Option<Vec<u8>>, LayoutRefusal> {
    let Some(pixels) = shop.normalised_luma() else {
        return Ok(None);
    };
    let mut luma = Vec::new();
    luma.try_reserve_exact(pixels.len())
        .map_err(|_| LayoutRefusal::BorderLimit)?;
    luma.extend(pixels);
    Ok(Some(luma))
}

struct BorderSearch<'a> {
    shop: &'a PreparedPanel,
    viewport: ListViewport,
    width: u32,
    radius: f64,
    support_radius: f64,
    residual: f64,
    probes: u32,
    luma: Option<Vec<u8>>,
}

impl<'a> BorderSearch<'a> {
    fn new(
        shop: &'a PreparedPanel,
        viewport: ListViewport,
        count: usize,
        radius_per_mille: u16,
    ) -> Result<Self, LayoutRefusal> {
        let width = shop.raster().width();
        let radius =
            f64::from(width) * f64::from(radius_per_mille) / f64::from(card_layout::PER_MILLE);
        let residual = f64::from(width) * frame_edge::RESIDUAL_FRACTION;
        let support_radius = radius.min(residual * 2. + 1.);
        let strip_size = |r: f64| (2. * r).ceil() as u64 + 2;
        let probes = frame_edge::PROBES.min(width);
        let per_border =
            u64::from(probes) * strip_size(radius) + u64::from(width) * strip_size(support_radius);
        if 2 * count as u64 * per_border > MAX_BORDER_SAMPLES {
            return Err(LayoutRefusal::BorderLimit);
        }
        Ok(Self {
            shop,
            viewport,
            width,
            radius,
            support_radius,
            residual,
            probes,
            luma: stretched(shop)?,
        })
    }

    fn verify(&self, ends: [f64; 2], index: usize, proposals: &[CardGeometry<'_>]) -> CardBorder {
        let Some(line) = self.find(ends) else {
            return CardBorder::Estimated(ends);
        };
        for (other, card) in proposals.iter().enumerate() {
            if index != other
                && [card.top, card.bottom]
                    .into_iter()
                    .any(|edge| intersects_band(line, edge.ends(), self.radius))
            {
                return CardBorder::Estimated(ends);
            }
        }
        CardBorder::Detected(line)
    }

    fn find(&self, [left, right]: [f64; 2]) -> Option<[f64; 2]> {
        if !self
            .viewport
            .contains(left.min(right), left.max(right), self.radius)
        {
            return None;
        }
        let width = f64::from(self.width);
        let Self {
            probes, residual, ..
        } = *self;
        let mut peaks = Histogram::new();
        let mut strips = Vec::with_capacity(probes as usize);
        for probe in 0..probes {
            let column = (2 * probe + 1) * self.width / (2 * probes);
            let x = f64::from(column) + 0.5;
            let y = (right - left).mul_add(x / width, left);
            let mut strip = Vec::new();
            let first = self.strip(column, y, self.radius, &mut strip)?;
            peaks.observe_code(strip.array_windows().map(|&[a, b]| a.abs_diff(b)).max()?);
            strips.push((x, first, strip));
        }
        let threshold = peaks.percentile(frame_edge::PEAK_PER_MILLE)?.div_ceil(2);
        if threshold == 0 {
            return None;
        }
        let points = strips.iter().filter_map(|(x, first, strip)| {
            let edge = card_edge(*first, strip, threshold, 2. * residual)?;
            edge.stroke.map(|_| (*x, edge.centre))
        });
        let line = frame_edge::fit_line(points, 0., width, probes, residual)?;
        let ends = [line.at(0.), line.at(width)];
        let [a, b] = ends;
        if (a - left).abs() > self.radius || (b - right).abs() > self.radius {
            return None;
        }
        self.continuous(&line, threshold).then_some(ends)
    }

    fn strip(&self, x: u32, centre: f64, radius: f64, samples: &mut Vec<u8>) -> Option<u32> {
        let luma = self.luma.as_ref()?;
        let first = (centre - radius).ceil() as u32;
        let start = first.checked_sub(1)?;
        let last = (centre + radius).floor() as u32;
        if first > last
            || last >= self.shop.raster().height()
            || !self
                .viewport
                .contains(f64::from(start), f64::from(last + 1), 0.)
        {
            return None;
        }
        samples.clear();
        samples.reserve((last - first + 2) as usize);
        for row in start..=last {
            let index = (row * self.width + x) as usize;
            if !self.shop.eligible(index) {
                return None;
            }
            samples.push(*luma.get(index)?);
        }
        Some(first)
    }

    fn continuous(&self, line: &frame_edge::Line, threshold: u8) -> bool {
        let residual = self.residual;
        let mut samples = Vec::new();
        let mut previous = None;
        let mut gap = 0;
        let mut support = 0;
        for column in 0..self.width {
            let centre = line.at(f64::from(column) + 0.5);
            let Some(first) = self.strip(column, centre, self.support_radius, &mut samples) else {
                return false;
            };
            let stroke = card_edge(first, &samples, threshold, residual * 2.)
                .filter(|edge| (edge.centre - centre).abs() <= residual + 0.5)
                .and_then(|edge| edge.stroke);
            if let Some(current) = stroke {
                if previous
                    .as_ref()
                    .is_some_and(|prior| !current.touches(prior))
                {
                    return false;
                }
                previous = Some(current);
                gap = 0;
                support += 1;
            } else {
                previous = None;
                gap += 1;
                if gap * MAX_GAP_DIVISOR > self.width {
                    return false;
                }
            }
        }
        support * 4 >= self.width * 3
    }
}
