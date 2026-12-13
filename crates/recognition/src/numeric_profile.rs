// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative field bands for one rectified shop layout.

use crate::card_layout::CompleteCard;
use crate::numeric_reading::DecimalPrices;

/// Relative round-off allowance for projection onto both edges and interpolation between them.
const BAND_ROUNDING: f64 = 8. * f64::EPSILON;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Band {
    Quantity,
    Price,
}

/// Right-column threshold, field boundaries and price precision for a shop layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumericProfile {
    column_start: f64,
    quantity_end: f64,
    price_end: f64,
    pub(crate) decimals: DecimalPrices,
}

impl NumericProfile {
    /// Sets the minimum horizontal centre as a fraction of panel width and both lower edges as fractions of card height.
    /// All fractions must be interior and the quantity must end above the price.
    #[must_use]
    pub fn new(
        column_start: f64,
        quantity_end: f64,
        price_end: f64,
        decimals: DecimalPrices,
    ) -> Option<Self> {
        (0. < column_start
            && column_start < 1.
            && 0. < quantity_end
            && quantity_end < price_end
            && price_end < 1.)
            .then_some(Self {
                column_start,
                quantity_end,
                price_end,
                decimals,
            })
    }

    pub(crate) fn band(
        self,
        card: &CompleteCard,
        dimensions: [u32; 2],
        corners: [[f64; 2]; 4],
    ) -> Option<Band> {
        let [width, height] = dimensions.map(f64::from);
        let clearance = height * BAND_ROUNDING;
        let centre = corners.map(|[x, _]| x).into_iter().sum::<f64>() / 4.;
        if centre < self.column_start * width {
            return None;
        }
        let classify = |[x, y]: [f64; 2]| {
            let top = card.top.at(x / width);
            let height = card.bottom.at(x / width) - top;
            let separator = self.quantity_end.mul_add(height, top);
            if top + clearance < y && y < separator - clearance {
                Some(Band::Quantity)
            } else if separator + clearance < y
                && y < self.price_end.mul_add(height, top) - clearance
            {
                Some(Band::Price)
            } else {
                None
            }
        };
        let [first, b, c, d] = corners.map(classify);
        let band = first?;
        [b, c, d]
            .into_iter()
            .all(|other| other == first)
            .then_some(band)
    }
}
