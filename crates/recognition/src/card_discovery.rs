// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Consecutive horizontal border candidates for the masked shop preview.

use crate::card_borders;
use crate::card_layout::{self, CaptureLayout, CardBorder, CardGeometry, ListViewport};
use crate::frame_edge;
use crate::layout_refusal::LayoutRefusal;
use crate::panel_geometry::{PreparedPanel, PreparedPanels};
use std::ops::RangeInclusive;

/// Fixed preview settings. The fractions refer to the rectified shop.
struct DiscoverySettings {
    /// Ordered panel-height fractions below the tabs and above the frame, 0 to 1.
    list: RangeInclusive<f64>,
    /// Card heights as fractions of panel width, strictly between 0 and 1.
    card_height: RangeInclusive<f64>,
    /// Additional heights requiring a second independently measured outline.
    repeated_height: RangeInclusive<f64>,
    /// Maximum gap between successive cards as a fraction of panel width.
    max_gutter: f64,
    /// Viewport clearance in thousandths of card height, 1 to 499.
    margin_per_mille: u16,
    /// Border search radius in thousandths of panel width, 1 to 100.
    radius_per_mille: u16,
    /// Minimum change in stretched luma codes, 1 to 255.
    gradient: u8,
    /// Minimum fraction of columns agreeing on direction, over half and at most one.
    support: f64,
}

impl Default for DiscoverySettings {
    fn default() -> Self {
        Self {
            list: 0.115..=0.95,
            card_height: 0.28..=0.315,
            repeated_height: 0.25..=0.36,
            max_gutter: 0.035,
            margin_per_mille: 50,
            radius_per_mille: 7,
            gradient: 4,
            support: 2. / 3.,
        }
    }
}

impl<Origin: Copy> PreparedPanels<Origin> {
    /// Searches the masked shop for card outlines under an uncalibrated preview profile.
    ///
    /// # Errors
    /// Refuses competing pairs, invalid geometry and excessive candidate or sampling costs.
    pub fn discover_shop_layout(&self) -> Result<CaptureLayout, LayoutRefusal> {
        let settings = DiscoverySettings::default();
        let shop = self.shop();
        let height = f64::from(shop.raster().height());
        let width = f64::from(shop.raster().width());
        let viewport = ListViewport::new(
            height * settings.list.start(),
            height * settings.list.end(),
            settings.margin_per_mille,
        )?;
        let strokes = settings.horizontal_strokes(shop, viewport)?;
        let candidates = settings.adjacent_pairs(&strokes, width, viewport)?;
        let mut measured = card_borders::measure_outlines(
            shop,
            viewport,
            &candidates.outlines,
            settings.radius_per_mille,
        )?;
        settings.require_neighbours(candidates, &mut measured, width);
        card_layout::assess_layout(self, viewport, &measured)
    }
}

#[derive(Default)]
struct Candidates {
    outlines: Vec<CardGeometry<'static>>,
    /// Each flag requires four consecutive strokes, including both sides of the gutter.
    paired_below: Vec<bool>,
}

impl DiscoverySettings {
    fn require_neighbours(
        &self,
        candidates: Candidates,
        measured: &mut Vec<CardGeometry<'_>>,
        width: f64,
    ) {
        let mut paired_above = false;
        let mut cards = measured.iter().peekable();
        let mut keep = candidates.paired_below;
        for (proposed, adjacent) in candidates.outlines.iter().zip(&mut keep) {
            let Some(card) = cards.next() else { break };
            let paired_below = *adjacent
                && cards
                    .peek()
                    .is_some_and(|next| self.repeated_pair(card, next, width));
            let height = proposed.bottom.at(0.5) - proposed.top.at(0.5);
            *adjacent =
                paired_above || paired_below || self.card_height.contains(&(height / width));
            paired_above = paired_below;
        }
        if let Some(&supported) = keep.last()
            && measured.len() > keep.len()
        {
            keep.push(supported);
        }
        let mut decisions = keep.into_iter();
        measured.retain(|_| decisions.next() == Some(true));
    }

    fn repeated_pair(
        &self,
        first: &CardGeometry<'_>,
        second: &CardGeometry<'_>,
        width: f64,
    ) -> bool {
        let edges = [first.top, first.bottom, second.top, second.bottom];
        edges
            .iter()
            .all(|edge| matches!(edge, CardBorder::Detected(_)))
            && [0., 1.]
                .into_iter()
                .all(|x| self.repeated_heights(edges.map(|edge| edge.at(x)), width))
    }

    fn repeated_heights(&self, [a, b, c, d]: [f64; 4], width: f64) -> bool {
        let gap = c - b;
        let first = b - a;
        let second = d - c;
        gap > 2. * width * frame_edge::RESIDUAL_FRACTION
            && gap <= width * self.max_gutter
            && (first - second).abs() <= gap
            && self.repeated_height.contains(&(first / width))
            && self.repeated_height.contains(&(second / width))
    }

    fn adjacent_pairs(
        &self,
        strokes: &[Option<f64>],
        width: f64,
        viewport: ListViewport,
    ) -> Result<Candidates, LayoutRefusal> {
        let mut cards = Candidates::default();
        let mut previous_end = None;
        let repeated = |start: usize| {
            let Some(&[Some(a), Some(b), Some(c), Some(d)]) = strokes.get(start..start + 4) else {
                return false;
            };
            self.repeated_heights([a, b, c, d], width)
        };
        for (index, &pair) in strokes.array_windows().enumerate() {
            let [Some(top), Some(bottom)] = pair else {
                continue;
            };
            let paired_below = repeated(index);
            if !self.card_height.contains(&((bottom - top) / width))
                && !paired_below
                && !index.checked_sub(2).is_some_and(repeated)
            {
                continue;
            }
            if previous_end == Some(index) {
                return Err(LayoutRefusal::Card);
            }
            previous_end = Some(index + 1);
            cards.outlines.push(proposal(top, bottom));
            cards.paired_below.push(paired_below);
        }
        // A clipped neighbour needs a narrow gutter after the last paired outline.
        if let [.., Some(start), Some(previous), Some(top)] = strokes
            && previous_end == strokes.len().checked_sub(2)
            && top - previous <= self.max_gutter * width
            && viewport.fraction(top + (previous - start)) > 1.
        {
            cards
                .outlines
                .push(proposal(*top, top + (previous - start)));
        }
        Ok(cards)
    }

    fn horizontal_strokes(
        &self,
        shop: &PreparedPanel,
        viewport: ListViewport,
    ) -> Result<Vec<Option<f64>>, LayoutRefusal> {
        let Some(stretch) = shop.tone().and_then(|tone| tone.stretch()) else {
            return Ok(Vec::new());
        };
        let width = shop.raster().width();
        let span = (f64::from(width) * frame_edge::RESIDUAL_FRACTION).ceil() as usize;
        let mut starts = Vec::new();
        let mut previous = None;
        for (offset, row) in shop
            .raster()
            .argb()
            .chunks_exact(width as usize)
            .enumerate()
        {
            let Some(above) = previous.replace(row) else {
                continue;
            };
            if viewport.contains(offset as f64 - 1., offset as f64 + 1., 0.)
                && self.broad_gradient(above, row, &stretch)
            {
                starts.push(offset);
            }
        }
        stroke_centres(&starts, span)
    }

    fn broad_gradient(&self, above: &[u32], below: &[u32], stretch: &impl Fn(u32) -> u8) -> bool {
        let mut rising = 0;
        let mut falling = 0;
        for (&a, &b) in above.iter().zip(below) {
            let (a, b) = (stretch(a), stretch(b));
            if a.abs_diff(b) >= self.gradient {
                if a < b {
                    rising += 1;
                } else {
                    falling += 1;
                }
            }
        }
        f64::from(rising.max(falling)) >= self.support * above.len() as f64
    }
}

fn proposal(top: f64, bottom: f64) -> CardGeometry<'static> {
    CardGeometry {
        top: CardBorder::Estimated([top; 2]),
        bottom: CardBorder::Estimated([bottom; 2]),
        name: None,
        price_digits: &[],
    }
}

/// Keeps unresolved dividers in sequence so card candidates cannot bridge them.
fn stroke_centres(starts: &[usize], span: usize) -> Result<Vec<Option<f64>>, LayoutRefusal> {
    let mut strokes = Vec::new();
    for group in starts.chunk_by(|a, b| b - a <= span) {
        if strokes.len() == card_layout::CARD_LIMIT * 2 {
            return Err(LayoutRefusal::CardLimit);
        }
        let centre = match group {
            [first, .., last] if last - first <= span => {
                Some(f64::midpoint(*first as f64, *last as f64))
            }
            _ => None,
        };
        strokes.push(centre);
    }
    Ok(strokes)
}
