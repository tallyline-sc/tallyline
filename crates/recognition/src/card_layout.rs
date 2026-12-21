// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layout evidence for one shop list in rectified panel-edge coordinates.

use std::ops::Range;

use crate::layout_refusal::LayoutRefusal;
use crate::panel_geometry::PreparedPanels;
use crate::text_height::{GlyphSpan, Measurements, TextSize};

pub(crate) const CARD_LIMIT: usize = 128;
pub(crate) const PER_MILLE: u16 = 1_000;

/// Allows for projection and interpolation at both ends of a sloping border.
pub(crate) fn edge_clearance(height: u32) -> f64 {
    const BAND_ROUNDING: f64 = 8. * f64::EPSILON;
    f64::from(height) * BAND_ROUNDING
}

/// Top and bottom of the visible list with a relative safety margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListViewport {
    top: f64,
    bottom: f64,
    margin: f64,
}

impl ListViewport {
    /// Sets the lower tab edge, lower frame edge and margin in thousandths of card height.
    ///
    /// # Errors
    /// Requires finite ordered panel coordinates and a positive fraction below one half.
    pub fn new(top: f64, bottom: f64, margin_per_mille: u16) -> Result<Self, LayoutRefusal> {
        if !top.is_finite()
            || !bottom.is_finite()
            || top < 0.
            || top >= bottom
            || !(1..PER_MILLE / 2).contains(&margin_per_mille)
        {
            return Err(LayoutRefusal::Viewport);
        }
        Ok(Self {
            top,
            bottom,
            margin: f64::from(margin_per_mille) / f64::from(PER_MILLE),
        })
    }

    pub(crate) const fn top(self) -> f64 {
        self.top
    }

    pub(crate) fn validate(self, height: u32, candidates: usize) -> Result<(), LayoutRefusal> {
        if candidates > CARD_LIMIT {
            return Err(LayoutRefusal::CardLimit);
        }
        if self.bottom > f64::from(height) {
            return Err(LayoutRefusal::Viewport);
        }
        Ok(())
    }

    pub(crate) fn fraction(self, y: f64) -> f64 {
        (y - self.top) / (self.bottom - self.top)
    }

    pub(crate) fn relative_clearance(self, card: &CompleteCard, height: u32) -> (f64, f64) {
        let [a, b] = card.top.ends();
        let [c, d] = card.bottom.ends();
        let span = self.bottom - self.top;
        let distance = (a.min(b) - self.top).min(self.bottom - c.max(d));
        (distance / span, edge_clearance(height) / span)
    }

    pub(crate) fn contains(self, top: f64, bottom: f64, margin: f64) -> bool {
        top - self.top >= margin && self.bottom - bottom >= margin
    }
}

/// Border heights at the left and right panel edges in rectified coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardBorder {
    /// Both endpoints belong to a detected border.
    Detected([f64; 2]),
    /// Layout has an extent for testing name clearance only.
    Estimated([f64; 2]),
}

impl CardBorder {
    pub(crate) fn at(self, fraction: f64) -> f64 {
        let [left, right] = self.ends();
        (right - left).mul_add(fraction, left)
    }

    pub(crate) fn ends(self) -> [f64; 2] {
        match self {
            Self::Detected(ends) | Self::Estimated(ends) => ends,
        }
    }
}

/// Geometry belonging to one candidate in a single capture.
#[derive(Clone, Debug, PartialEq)]
pub struct CardGeometry<'a> {
    /// Upper border after rectification.
    pub top: CardBorder,
    /// Lower border after rectification.
    pub bottom: CardBorder,
    /// Vertical extent of the entire name across all lines, if known.
    pub name: Option<Range<f64>>,
    /// Measured price digit ink spans, empty when the measurement is unavailable.
    pub price_digits: &'a [GlyphSpan],
}

impl CardGeometry<'_> {
    pub(crate) fn heights(&self) -> Result<[f64; 2], LayoutRefusal> {
        let [a, b] = self.top.ends();
        let [c, d] = self.bottom.ends();
        let heights = [c - a, d - b];
        if heights.iter().any(|&h| !h.is_finite() || h <= 0.) {
            return Err(LayoutRefusal::Card);
        }
        Ok(heights)
    }
}

/// Permitted use of one candidate before field assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardLayout {
    /// The observed borders clear the viewport by the required margin.
    Complete,
    /// No row or stitching evidence may come from this card.
    PartialCard {
        /// Only a name clearing the viewport margin can signal a possible gap.
        name_for_gap: bool,
    },
}

#[derive(Debug, PartialEq)]
pub(crate) struct CompleteCard {
    pub(crate) index: usize,
    pub(crate) top: CardBorder,
    pub(crate) bottom: CardBorder,
}

impl CompleteCard {
    fn overlaps(&self, index: usize, other: &CardGeometry<'_>) -> bool {
        self.index != index && !above(self.bottom, other.top) && !above(other.bottom, self.top)
    }
}

fn above(bottom: CardBorder, top: CardBorder) -> bool {
    let [bottom_left, bottom_right] = bottom.ends();
    let [top_left, top_right] = top.ends();
    bottom_left <= top_left && bottom_right <= top_right
}

/// One layout decision per candidate in the supplied order.
#[derive(Debug, PartialEq)]
pub struct CaptureLayout {
    cards: Vec<CardLayout>,
    complete: Vec<CompleteCard>,
    pub(crate) partial: Vec<(usize, [CardBorder; 2])>,
    pub(crate) viewport: ListViewport,
    overlaps: bool,
    pub(crate) dimensions: [u32; 2],
    prices: Measurements,
}

impl CaptureLayout {
    pub(crate) fn separated_cards(&self) -> Result<&[CompleteCard], LayoutRefusal> {
        if self.overlaps {
            return Err(LayoutRefusal::Card);
        }
        Ok(&self.complete)
    }

    /// Returns both complete and clipped candidates.
    #[must_use]
    pub fn cards(&self) -> &[CardLayout] {
        &self.cards
    }

    /// Returns the price-size constraint over all complete cards.
    #[must_use]
    pub fn price_size(&self) -> TextSize {
        self.prices.size()
    }

    /// Returns the smallest observed price digit height in decoded pixels, if any.
    #[must_use]
    pub const fn minimum_observed_px(&self) -> Option<f64> {
        self.prices.minimum
    }

    /// Yields complete candidate indices from top to bottom at the panel centre.
    pub fn complete_indices(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        self.complete.iter().map(|card| card.index)
    }
}

/// Classifies the card observations of one prepared shop panel.
///
/// # Errors
/// Refuses invalid geometry, more than 128 candidates or more than 128 digits per complete card.
pub fn assess_layout(
    panels: &PreparedPanels<impl Copy>,
    viewport: ListViewport,
    cards: &[CardGeometry<'_>],
) -> Result<CaptureLayout, LayoutRefusal> {
    let raster = panels.shop().raster();
    viewport.validate(raster.height(), cards.len())?;
    let mut layout = CaptureLayout {
        cards: Vec::with_capacity(cards.len()),
        complete: Vec::with_capacity(cards.len()),
        partial: Vec::new(),
        viewport,
        dimensions: [raster.width(), raster.height()],
        overlaps: false,
        prices: Measurements::default(),
    };
    for (index, card) in cards.iter().enumerate() {
        let decision = classify(viewport, card)?;
        if decision == CardLayout::Complete {
            layout.complete.push(CompleteCard {
                index,
                top: card.top,
                bottom: card.bottom,
            });
            let width = f64::from(raster.width());
            layout.prices.observe(
                panels.shop(),
                |x| card.top.at(x / width)..card.bottom.at(x / width),
                card.price_digits,
            )?;
        } else {
            layout.partial.push((index, [card.top, card.bottom]));
        }
        layout.cards.push(decision);
    }
    layout
        .complete
        .sort_by(|a, b| a.top.at(0.5).total_cmp(&b.top.at(0.5)));
    layout.overlaps = layout.complete.iter().any(|complete| {
        cards
            .iter()
            .enumerate()
            .any(|(index, other)| complete.overlaps(index, other))
    });
    Ok(layout)
}

fn classify(viewport: ListViewport, card: &CardGeometry<'_>) -> Result<CardLayout, LayoutRefusal> {
    let [a, b] = card.top.ends();
    let [c, d] = card.bottom.ends();
    let [left, right] = card.heights()?;
    let margin = left.max(right) * viewport.margin;
    if margin <= 0. {
        return Err(LayoutRefusal::Card);
    }
    if matches!(card.top, CardBorder::Detected(_))
        && matches!(card.bottom, CardBorder::Detected(_))
        && viewport.contains(a.min(b), c.max(d), margin)
    {
        return Ok(CardLayout::Complete);
    }
    let name_for_gap = card
        .name
        .as_ref()
        .is_some_and(|name| viewport.clears_name([card.top, card.bottom], name.clone()));
    Ok(CardLayout::PartialCard { name_for_gap })
}

impl ListViewport {
    pub(crate) fn clears_name(self, [top, bottom]: [CardBorder; 2], name: Range<f64>) -> bool {
        let [a, b] = top.ends();
        let [c, d] = bottom.ends();
        let margin = (c - a).max(d - b) * self.margin;
        name.start < name.end
            && name.start >= a.max(b)
            && name.end <= c.min(d)
            && self.contains(name.start, name.end, margin)
    }
}
