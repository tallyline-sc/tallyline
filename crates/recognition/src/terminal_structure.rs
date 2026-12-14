// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transient layout clues in decoded image coordinates.

use crate::numeric_reading::{DecimalPrices, NumericReading};
use crate::price_token::{self, PriceToken};

pub(crate) fn literal_price(text: &str) -> bool {
    let Some(number) = text.strip_prefix('¤').and_then(|s| s.strip_suffix("/SCU")) else {
        return false;
    };
    if number.ends_with(['K', 'M']) {
        return false;
    }
    matches!(
        price_token::parse_price_token(text, DecimalPrices::WholeOnly, None),
        PriceToken::CurrencyGlyph(NumericReading::Candidates { raw: Some(_), .. })
    )
}

type Quad = [[f64; 2]; 4];
const MAX_OVERLAPPING_REGIONS: usize = 256;

pub(crate) struct RegionLimit;

/// Tracks unresolved price regions until a separating edge proves two occurrences.
#[derive(Default)]
pub(crate) struct PriceOverlap {
    regions: Vec<Quad>,
    separated: bool,
}

impl PriceOverlap {
    pub(crate) fn observe(&mut self, corners: Quad) -> Result<(), RegionLimit> {
        if self.separated || self.regions.contains(&corners) {
            return Ok(());
        }
        if self.regions.iter().any(|other| disjoint(*other, corners)) {
            self.separated = true;
        } else if self.regions.len() == MAX_OVERLAPPING_REGIONS {
            return Err(RegionLimit);
        } else {
            self.regions.push(corners);
        }
        Ok(())
    }

    pub(crate) fn separated(&self) -> bool {
        self.separated
    }
}

fn disjoint(left: Quad, right: Quad) -> bool {
    outside_edge(left, right) || outside_edge(right, left)
}

/// The interior of each clockwise image edge has positive cross product.
fn outside_edge([a, b, c, d]: Quad, other: Quad) -> bool {
    const CROSS_ERROR: f64 = 8.0 * f64::EPSILON;
    [(a, b), (b, c), (c, d), (d, a)]
        .into_iter()
        .any(|([x, y], [u, v])| {
            other.iter().all(|[px, py]| {
                let left = (u - x) * (py - y);
                let right = (v - y) * (px - x);
                let tolerance = CROSS_ERROR * (left.abs() + right.abs());
                left - right < -tolerance
            })
        })
}
