// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Section headers in the gaps of one rectified shop list.

use crate::card_field::CardPosition;
use crate::card_layout::{self, CaptureLayout, CardBorder, CardLayout, CompleteCard};
use crate::cargo_boxes;
use crate::cargo_observation::CargoObservation;
use crate::header_lines::HeaderLines;
use crate::layout_refusal::LayoutRefusal;
use crate::numeric_fields::{CardNumbers, NumericBox};
use crate::numeric_pass::{NumericPass, RectifiedLine};
use crate::numeric_profile::NumericProfile;
use crate::panel_geometry::PreparedPanels;
use crate::quantity_token::QuantityLayout;
use crate::shop_cargo::{Reading, Strip};
use crate::shop_header::{Section, SectionHeader};
use crate::shop_names::NamePass;
use crate::tab_fill::TabFills;
use crate::text_line;
use crate::tone_profile::ToneFindings;
use tallyline_reference_data::api::model::LocationEvidence;
use tallyline_shared_kernel::api::model::{ImageRaster, TradeSide};

/// Decision before manual confirmation of the capture side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideDecision {
    /// One side is supported without contradiction.
    Resolved(TradeSide),
    /// Both sides require a choice because no witness suffices.
    Ambiguous,
    /// Both sides require a choice because witnesses conflict.
    Inconsistent,
}

impl SideDecision {
    fn combine(self, evidence: TradeSide) -> Self {
        match self {
            Self::Ambiguous => Self::Resolved(evidence),
            Self::Resolved(side) if side == evidence => self,
            Self::Resolved(_) | Self::Inconsistent => Self::Inconsistent,
        }
    }
}

/// Located shop evidence with no retained OCR strings.
#[derive(Debug, PartialEq)]
pub struct ShopReading {
    pub(crate) cards: Box<[CardLayout]>,
    headers: Vec<SectionHeader>,
    cargo: Vec<Reading>,
    numbers: Vec<CardNumbers>,
    sections: Vec<(CardPosition, Option<usize>)>,
    leading: usize,
    pub(crate) contested: bool,
    pub(crate) contested_bottom: bool,
    pub(crate) last_header: Option<std::ops::Range<f64>>,
    side: SideDecision,
}

pub(crate) enum CardHeading<'a> {
    Leading,
    Contested,
    Local(&'a SectionHeader),
}

impl ShopReading {
    pub(crate) fn compatible(&self, side: TradeSide) -> bool {
        match self.side {
            SideDecision::Ambiguous => true,
            SideDecision::Inconsistent => false,
            SideDecision::Resolved(found) => found == side,
        }
    }

    pub(crate) fn uncontested_positions(&self) -> impl Iterator<Item = CardPosition> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter_map(|(position, &(card, header))| {
                (position < self.leading || header.is_some()).then_some(card)
            })
    }

    pub(crate) fn headings(&self) -> impl Iterator<Item = (usize, CardHeading<'_>)> {
        self.sections
            .iter()
            .enumerate()
            .map(|(position, &(card, header))| {
                let heading = match header.and_then(|i| self.headers.get(i)) {
                    Some(header) => CardHeading::Local(header),
                    None if position < self.leading => CardHeading::Leading,
                    None => CardHeading::Contested,
                };
                (card.index, heading)
            })
    }

    /// Returns a complete card's size reading unless the Buy selector and empty strip establish absence.
    #[must_use]
    pub fn cargo(
        &self,
        index: usize,
        side: TradeSide,
        selector: LocationEvidence<'_>,
    ) -> Option<CargoObservation<'_>> {
        let position = self
            .sections
            .iter()
            .position(|(card, _)| card.index == index)?;
        self.cargo.get(position)?.observation(side, selector)
    }

    pub(crate) fn preview_fields(&self) -> impl Iterator<Item = (&CardNumbers, &Reading)> {
        self.numbers.iter().zip(&self.cargo)
    }

    /// Returns numeric evidence in screen order when a field profile was supplied.
    #[must_use]
    pub fn numbers(&self) -> &[CardNumbers] {
        &self.numbers
    }

    /// Returns visible headers in screen order.
    #[must_use]
    pub fn headers(&self) -> &[SectionHeader] {
        &self.headers
    }

    /// Returns the preceding header by original card index, if complete and locally assigned.
    #[must_use]
    pub fn section_for(&self, index: usize) -> Option<&SectionHeader> {
        let (_, header) = self.sections.iter().find(|(card, _)| card.index == index)?;
        self.headers.get((*header)?)
    }

    /// Yields complete indices in screen order under locally supported, non-collapsed headers.
    pub fn supported_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.sections.iter().filter_map(|&(card, header)| {
            let header = self.headers.get(header?)?;
            header.supported().then_some(card.index)
        })
    }

    /// Returns the side decision without a fallback.
    #[must_use]
    pub const fn side(&self) -> SideDecision {
        self.side
    }
}

/// Local reader for the prepared shop raster alone.
pub trait ShopDetector {
    /// Emits all detected lines in shop coordinates.
    ///
    /// # Errors
    /// Propagates rejected observations or detector failure.
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal>;
}

/// Transient observations for a single shop panel.
pub struct ShopLines<'a> {
    layout: &'a CaptureLayout,
    complete: &'a [CompleteCard],
    remaining: usize,
    refusal: Option<LayoutRefusal>,
    quantities: Vec<bool>,
    strips: Vec<Strip>,
    numbers: Option<NumericPass<'a>>,
    names: Option<NamePass<'a>>,
    headers: HeaderLines,
}

impl ShopLines<'_> {
    /// Accepts one line with clockwise corners starting at the top left.
    ///
    /// # Errors
    /// Refuses invalid geometry or a line exceeding the per-raster or byte limit.
    pub fn observe(&mut self, text: &str, corners: [[f64; 2]; 4]) -> Result<(), LayoutRefusal> {
        self.accept(text, corners, None)
    }

    /// Measures a possible currency prefix before releasing the upright line crop.
    /// An absent or uncertain first-character span preserves the original hypotheses.
    ///
    /// # Errors
    /// Invalid shop geometry or excessive input invalidates the entire pass.
    pub fn observe_rectified(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        crop: &ImageRaster,
        first: Option<std::ops::Range<u32>>,
    ) -> Result<(), LayoutRefusal> {
        self.accept(
            text,
            corners,
            first.map(|first| RectifiedLine { crop, first }),
        )
    }

    fn accept(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        rectified: Option<RectifiedLine<'_>>,
    ) -> Result<(), LayoutRefusal> {
        if let Some(reason) = self.refusal {
            return Err(reason);
        }
        let result = self.record(text, corners, rectified);
        self.refusal = result.err();
        result
    }

    fn record(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        rectified: Option<RectifiedLine<'_>>,
    ) -> Result<(), LayoutRefusal> {
        if self.remaining == 0 || text.len() > text_line::MAX_BYTES {
            return Err(LayoutRefusal::FieldLimit);
        }
        let index = text_line::MAX_PER_RASTER - self.remaining;
        self.remaining -= 1;
        if !text_line::valid_corners(corners, self.layout.dimensions) {
            return Err(LayoutRefusal::Field);
        }
        let width = f64::from(self.layout.dimensions[0]);
        let mut touches_sizes = false;
        for (card, strip) in self.complete.iter().zip(&mut self.strips) {
            touches_sizes |= strip.observe(card, width, text, corners);
        }
        let [a, b, c, d] = corners;
        let top = a[1].min(b[1]);
        if let Some(names) = &mut self.names {
            names.observe(self.layout, text, corners)?;
        }
        if touches_sizes || !self.layout.viewport.contains(top, c[1].max(d[1]), 0.) {
            return Ok(());
        }
        if let Some(numbers) = &mut self.numbers {
            numbers.observe(
                self.complete,
                self.layout.dimensions,
                index,
                &NumericBox {
                    text,
                    corners,
                    price_geometry: None,
                    quantity_layout: QuantityLayout::Isolated,
                },
                rectified,
            );
        }
        let clearance = card_layout::edge_clearance(self.layout.dimensions[1]);
        let above = |edge: CardBorder| {
            corners
                .iter()
                .all(|&[x, y]| y < edge.at(x / width) - clearance)
        };
        let below = |edge: CardBorder| {
            corners
                .iter()
                .all(|&[x, y]| y > edge.at(x / width) + clearance)
        };
        if text_line::matches_label(text, "SHOP QUANTITY") {
            for (card, seen) in self.complete.iter().zip(&mut self.quantities) {
                if below(card.top) && above(card.bottom) {
                    *seen = true;
                    return Ok(());
                }
            }
        }
        if self
            .layout
            .partial
            .iter()
            .any(|&(_, [start, end])| !above(start) && !below(end))
        {
            return Ok(());
        }
        let mut preceding = 0;
        for card in self.complete {
            if below(card.bottom) {
                preceding += 1;
            } else if !above(card.top) {
                return Ok(());
            }
        }
        let permitted = self.names.is_none() || Section::at_inset(corners, width);
        self.headers
            .observe(text, corners, preceding, width, permitted);
        Ok(())
    }

    fn finish(self) -> ShopReading {
        let disputed_footer = self.names.is_some_and(|pass| pass.disputed_footer);
        let headers = self.headers.ordered(f64::from(self.layout.dimensions[0]));
        let mut visible = headers.iter().peekable();
        let mut index = 0;
        let mut current = None;
        let sections = self
            .complete
            .iter()
            .enumerate()
            .map(|(position, card)| {
                while let Some(located) = visible.next_if(|located| located.preceding <= position) {
                    current = (!located.contested).then_some(index);
                    index += usize::from(located.header.is_some());
                }
                (self.layout.position(card), current)
            })
            .collect();
        let labels = if !self.quantities.is_empty() && self.quantities.iter().all(|&seen| seen) {
            SideDecision::Resolved(TradeSide::Buy)
        } else {
            SideDecision::Ambiguous
        };
        let side = headers
            .iter()
            .filter_map(|located| located.header?.section.witness())
            .fold(labels, SideDecision::combine);
        ShopReading {
            cards: self.layout.cards().into(),
            cargo: self.strips.into_iter().map(Strip::finish).collect(),
            numbers: self.numbers.map(NumericPass::finish).unwrap_or_default(),
            leading: headers
                .first()
                .map_or(self.complete.len(), |first| first.preceding),
            contested: disputed_footer || headers.iter().any(|header| header.contested),
            last_header: headers.last().map(|last| {
                self.layout.viewport.fraction(last.top)..self.layout.viewport.fraction(last.bottom)
            }),
            contested_bottom: disputed_footer || headers.last().is_some_and(|last| last.contested),
            headers: headers
                .into_iter()
                .filter_map(|located| located.header)
                .collect(),
            sections,
            side,
        }
    }
}

impl CaptureLayout {
    /// Compares the tab fills with the text from the same shop.
    /// Suspect tone requires a positive text witness even for a clear tab.
    ///
    /// # Errors
    /// Propagates layout and detector failures from [Self::read_shop].
    pub fn read_shop_with_tabs(
        &self,
        panels: &PreparedPanels<impl Copy>,
        detector: &mut dyn ShopDetector,
        fills: &TabFills,
        tone: ToneFindings,
    ) -> Result<ShopReading, LayoutRefusal> {
        let mut reading = self.read_shop(panels, detector)?;
        if let Some(tab) = fills.compare(panels, self.viewport)
            && (!tone.requires_text_witness() || reading.side != SideDecision::Ambiguous)
        {
            reading.side = reading.side.combine(tab);
        }
        Ok(reading)
    }

    /// Reads section headers and quantity labels from shop text alone.
    ///
    /// # Errors
    /// Refuses dimension mismatches, overlapping cards, invalid observations or detector failure.
    pub fn read_shop(
        &self,
        panels: &PreparedPanels<impl Copy>,
        detector: &mut dyn ShopDetector,
    ) -> Result<ShopReading, LayoutRefusal> {
        self.read_lines(panels, detector, Vec::new(), None, None)
    }

    /// Reads headings, optional sizes and isolated numeric fields in a single shop pass.
    ///
    /// # Errors
    /// Refuses overlapping numeric and cargo bands, inconsistent layout, invalid lines or a failed reader.
    pub fn read_shop_fields(
        &self,
        panels: &PreparedPanels<impl Copy>,
        detector: &mut dyn ShopDetector,
        profile: NumericProfile,
    ) -> Result<ShopReading, LayoutRefusal> {
        if profile.price_end() > cargo_boxes::STRIP_START {
            return Err(LayoutRefusal::Field);
        }
        let numbers = NumericPass::new(profile, self.separated_cards()?);
        self.read_lines(
            panels,
            detector,
            Strip::prepare(self, panels)?,
            Some(numbers),
            None,
        )
    }

    pub(crate) fn read_lines<'a>(
        &'a self,
        panels: &PreparedPanels<impl Copy>,
        detector: &mut dyn ShopDetector,
        strips: Vec<Strip>,
        numbers: Option<NumericPass<'a>>,
        names: Option<NamePass<'a>>,
    ) -> Result<ShopReading, LayoutRefusal> {
        let shop = panels.shop().raster();
        if self.dimensions != [shop.width(), shop.height()] {
            return Err(LayoutRefusal::Viewport);
        }
        let mut lines = ShopLines {
            layout: self,
            strips,
            numbers,
            names,
            complete: self.separated_cards()?,
            remaining: text_line::MAX_PER_RASTER,
            refusal: None,
            quantities: vec![false; self.complete_indices().len()],
            headers: HeaderLines::default(),
        };
        detector.read_shop(shop, &mut lines)?;
        if let Some(reason) = lines.refusal {
            return Err(reason);
        }
        Ok(lines.finish())
    }
}
