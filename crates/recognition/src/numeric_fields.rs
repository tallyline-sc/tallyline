// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One numeric role per shop observation in a single capture.

use crate::card_layout::CaptureLayout;
use crate::layout_refusal::LayoutRefusal;
use crate::numeric_profile::{Band, NumericProfile};
use crate::price_token::{self, PriceGeometry, PriceToken};
use crate::quantity_token::{self, QuantityLayout, QuantityToken};
use crate::text_line;

/// One transient OCR observation with the extent of its candidate numeric segment.
#[derive(Clone, Copy)]
pub struct NumericBox<'a> {
    /// Original transcription including its unit and any attached name fragments.
    pub text: &'a str,
    /// Clockwise shop-panel edge coordinates starting at the top left.
    pub corners: [[f64; 2]; 4],
    /// Currency and first-character spans in the same rectified line, if measured.
    pub price_geometry: Option<&'a PriceGeometry>,
    /// Independently matched name fragments for a glued quantity.
    pub quantity_layout: QuantityLayout<'a>,
}

impl NumericBox<'_> {
    fn matches(&self, band: Band) -> bool {
        match band {
            Band::Price => {
                matches!(self.quantity_layout, QuantityLayout::Isolated)
                    && price_token::number_before_unit(self.text).is_some()
            }
            Band::Quantity => {
                self.price_geometry.is_none()
                    && quantity_token::number_before_unit(self.text, self.quantity_layout).is_some()
            }
        }
    }
}

/// Candidate count for a single numeric field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldMatch<T> {
    /// No eligible observation.
    Missing,
    /// Exactly one observation, whose spelling can still be uncertain.
    Single {
        /// Zero-based index in the supplied observation slice.
        line: usize,
        /// Field-specific parser evidence.
        reading: T,
    },
    /// Multiple observations compete for the same field.
    Ambiguous,
}

/// Parsed evidence for one complete card in the current capture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardNumbers {
    /// Zero-based candidate index from layout assessment.
    pub card_index: usize,
    /// Price-position evidence.
    pub price: FieldMatch<PriceToken>,
    /// Quantity-position evidence.
    pub quantity: FieldMatch<QuantityToken>,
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
        let mut results = Vec::with_capacity(cards.len());
        for card in cards {
            let mut prices = FieldMatch::Missing;
            let mut quantities = FieldMatch::Missing;
            for (index, line) in boxes.iter().enumerate() {
                let Some(band) = profile.band(card, self.dimensions, line.corners) else {
                    continue;
                };
                if line.matches(band) {
                    match band {
                        Band::Price => prices.record(index, line),
                        Band::Quantity => quantities.record(index, line),
                    }
                }
            }
            results.push(CardNumbers {
                card_index: card.index,
                price: prices.map(|line| {
                    price_token::parse_price_token(line.text, profile.decimals, line.price_geometry)
                }),
                quantity: quantities.map(|line| {
                    quantity_token::parse_quantity_token(line.text, line.quantity_layout)
                }),
            });
        }
        Ok(results)
    }
}

impl<T> FieldMatch<T> {
    fn record(&mut self, line: usize, reading: T) {
        *self = match self {
            Self::Missing => Self::Single { line, reading },
            Self::Single { .. } | Self::Ambiguous => Self::Ambiguous,
        };
    }

    fn map<U>(self, read: impl FnOnce(T) -> U) -> FieldMatch<U> {
        match self {
            Self::Missing => FieldMatch::Missing,
            Self::Single { line, reading } => FieldMatch::Single {
                line,
                reading: read(reading),
            },
            Self::Ambiguous => FieldMatch::Ambiguous,
        }
    }
}
