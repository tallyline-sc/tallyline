// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative field bands for one rectified shop layout.

use crate::card_layout::{self, CardBorder, CompleteCard};
use crate::numeric_reading::DecimalPrices;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Band {
    Quantity,
    Price,
    AcrossDivider,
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

    pub(crate) const fn price_end(self) -> f64 {
        self.price_end
    }

    pub(crate) fn band(
        self,
        card: &CompleteCard,
        dimensions: [u32; 2],
        corners: [[f64; 2]; 4],
    ) -> Option<Band> {
        self.in_number_column(dimensions, corners)
            .then(|| self.row_band([card.top, card.bottom], dimensions, corners))?
    }

    pub(crate) fn in_number_column(self, dimensions: [u32; 2], corners: [[f64; 2]; 4]) -> bool {
        let centre = corners.map(|[x, _]| x).into_iter().sum::<f64>() / 4.;
        centre >= self.column_start * f64::from(dimensions[0])
    }

    pub(crate) fn touches_fields(
        self,
        [upper, lower]: [CardBorder; 2],
        width: f64,
        corners: [[f64; 2]; 4],
    ) -> bool {
        corners.iter().any(|&[x, y]| y > upper.at(x / width))
            && corners.iter().any(|&[x, y]| {
                let top = upper.at(x / width);
                y < self.price_end.mul_add(lower.at(x / width) - top, top)
            })
    }

    pub(crate) fn row_band(
        self,
        [upper, lower]: [CardBorder; 2],
        dimensions: [u32; 2],
        corners: [[f64; 2]; 4],
    ) -> Option<Band> {
        let width = f64::from(dimensions[0]);
        let clearance = card_layout::edge_clearance(dimensions[1]);
        let classify = |[x, y]: [f64; 2]| {
            let top = upper.at(x / width);
            let height = lower.at(x / width) - top;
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
        if first == Some(Band::Quantity) && b == first && c == Some(Band::Price) && d == c {
            return Some(Band::AcrossDivider);
        }
        let band = first?;
        [b, c, d]
            .into_iter()
            .all(|other| other == first)
            .then_some(band)
    }
}
