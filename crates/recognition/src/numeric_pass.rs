// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One numeric role per shop observation in a single capture.

use crate::card_layout::{CaptureLayout, CompleteCard};
use crate::labelled_stock::LabelledStock;
use crate::layout_refusal::LayoutRefusal;
use crate::numeric_fields::{CardNumbers, FieldMatch, NumericBox};
use crate::numeric_profile::{Band, NumericProfile};
use crate::price_token::{self, PriceGeometry};
use crate::quantity_token::{self, QuantityLayout};
use crate::shop_ink;
use crate::text_line;
use tallyline_shared_kernel::api::model::ImageRaster;

impl NumericBox<'_> {
    fn matches(&self, band: Band) -> bool {
        match band {
            Band::Price => {
                matches!(self.quantity_layout, QuantityLayout::Isolated)
                    && price_token::number_before_unit(self.text).is_some()
            }
            Band::Quantity | Band::AcrossDivider => {
                (band == Band::Quantity || LabelledStock::eligible(self))
                    && self.price_geometry.is_none()
                    && quantity_token::number_before_unit(self.text, self.quantity_layout).is_some()
            }
        }
    }
}

impl CaptureLayout {
    /// Assigns observations to complete cards in screen order before parsing their numbers.
    ///
    /// # Errors
    /// Refuses a complete card overlapping any candidate, invalid box geometry, more than 1,000 boxes
    /// or more than 4,096 UTF-8 bytes in one line.
    pub fn assign_numbers(
        &self,
        profile: NumericProfile,
        boxes: &[NumericBox<'_>],
    ) -> Result<Vec<CardNumbers>, LayoutRefusal> {
        if boxes.len() > text_line::MAX_PER_RASTER
            || boxes
                .iter()
                .any(|line| line.text.len() > text_line::MAX_BYTES)
        {
            return Err(LayoutRefusal::FieldLimit);
        }
        if boxes
            .iter()
            .any(|line| !text_line::valid_corners(line.corners, self.dimensions))
        {
            return Err(LayoutRefusal::Field);
        }
        let cards = self.separated_cards()?;
        let mut results = NumericPass::new(profile, cards);
        for (index, line) in boxes.iter().enumerate() {
            results.observe(cards, self.dimensions, index, line, None);
        }
        Ok(results.finish())
    }
}

pub(crate) struct RectifiedLine<'a> {
    pub(crate) crop: &'a ImageRaster,
    pub(crate) first: std::ops::Range<u32>,
}

impl RectifiedLine<'_> {
    fn measure(
        self,
        line: &NumericBox<'_>,
        dimensions: [u32; 2],
        remaining: &mut usize,
    ) -> Option<PriceGeometry> {
        if !price_token::needs_alignment(line.text)
            || line.text.len() > crate::numeric_reading::MAX_NUMBER_BYTES
            || self.crop.argb().len() > shop_ink::MAX_FIELD_PIXELS
        {
            return None;
        }
        *remaining = remaining.checked_sub(self.crop.argb().len())?;
        PriceGeometry::measure(self.crop, line.corners, dimensions, self.first)
    }
}

/// Accumulates typed readings without retaining recognised text.
pub(crate) struct NumericPass<'a> {
    measurements: Option<Measurements<'a>>,
    currency_budget: Option<usize>,
    profile: NumericProfile,
    fields: Vec<CardNumbers>,
    labelled: Vec<LabelledStock>,
}

struct Measurements<'a> {
    raster: &'a ImageRaster,
    remaining: usize,
    heights: &'a mut Vec<Option<u32>>,
}

impl Measurements<'_> {
    fn record(&mut self, index: usize, line: &NumericBox<'_>) {
        let [_, _, width, height] = text_line::bounds(line.corners);
        let area = (width as usize).saturating_mul(height as usize);
        if area > self.remaining || area > shop_ink::MAX_FIELD_PIXELS {
            return;
        }
        self.remaining -= area;
        let measured = shop_ink::digit_height(self.raster, line.corners, line.text);
        self.heights.resize(index, None);
        self.heights.push(measured);
    }
}

impl<'a> NumericPass<'a> {
    pub(crate) fn new(profile: NumericProfile, cards: &[CompleteCard]) -> Self {
        Self {
            profile,
            measurements: None,
            currency_budget: None,
            labelled: cards.iter().map(|_| LabelledStock::new()).collect(),
            fields: cards
                .iter()
                .map(|card| CardNumbers {
                    card_index: card.index,
                    price: FieldMatch::Missing,
                    quantity: FieldMatch::Missing,
                })
                .collect(),
        }
    }

    pub(crate) fn measuring(
        mut self,
        raster: &'a ImageRaster,
        heights: &'a mut Vec<Option<u32>>,
    ) -> Self {
        self.measurements = Some(Measurements {
            raster,
            // Bound total digit work to one additional pass over the shop.
            remaining: raster.argb().len(),
            heights,
        });
        self
    }

    pub(crate) fn observe(
        &mut self,
        cards: &[CompleteCard],
        dimensions: [u32; 2],
        index: usize,
        line: &NumericBox<'_>,
        rectified: Option<RectifiedLine<'_>>,
    ) {
        for ((card, fields), labelled) in cards.iter().zip(&mut self.fields).zip(&mut self.labelled)
        {
            let Some(band) = self.profile.band(card, dimensions, line.corners) else {
                continue;
            };
            if band == Band::Quantity && text_line::matches_label(line.text, "SHOP QUANTITY") {
                labelled.heading(index, line.corners);
            }
            if line.matches(band) {
                if let Some(measurements) = &mut self.measurements {
                    measurements.record(index, line);
                }
                match band {
                    Band::AcrossDivider => labelled.stock(index, line),
                    Band::Price => {
                        labelled.price(line.text);
                        let geometry = rectified.and_then(|crop| {
                            let budget = self.currency_budget.get_or_insert_with(|| {
                                dimensions[0] as usize * dimensions[1] as usize
                            });
                            crop.measure(line, dimensions, budget)
                        });
                        fields.price.record(
                            index,
                            line.corners,
                            price_token::parse_price_token(
                                line.text,
                                self.profile.decimals,
                                line.price_geometry.or(geometry.as_ref()),
                            ),
                        );
                    }
                    Band::Quantity => fields.quantity.record(
                        index,
                        line.corners,
                        quantity_token::parse_quantity_token(line.text, line.quantity_layout),
                    ),
                }
            }
            break;
        }
    }

    pub(crate) fn finish(mut self) -> Vec<CardNumbers> {
        for (labelled, fields) in self.labelled.into_iter().zip(&mut self.fields) {
            labelled.resolve(fields);
        }
        self.fields
    }
}
