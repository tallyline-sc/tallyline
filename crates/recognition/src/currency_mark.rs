// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent currency-mark evidence in an upright Small price line.

use crate::inventory_ink;
use crate::price_token::PriceGeometry;
use crate::shop_ink::MAX_FIELD_PIXELS;
use std::ops::Range;
use tallyline_shared_kernel::api::model::ImageRaster;

impl PriceGeometry {
    /// Aligns the first emission with a distinct currency mark or the adjacent digit.
    /// Both the crop and the half-open emission must use original rectified pixels.
    #[must_use]
    pub fn measure(
        crop: &ImageRaster,
        corners: [[f64; 2]; 4],
        dimensions: [u32; 2],
        first_character: Range<u32>,
    ) -> Option<Self> {
        if first_character.is_empty()
            || first_character.end > crop.width()
            || crop.argb().len() > MAX_FIELD_PIXELS
        {
            return None;
        }
        inventory_ink::upright_map(crop, corners, dimensions)?;
        let ink = inventory_ink::classify(crop.argb().iter().copied())?;
        let width = crop.width() as usize;
        let height = crop.height() as usize;
        let drawn = |x: usize, y: usize| crop.argb().get(y * width + x).copied().is_some_and(&ink);
        let [symbol, digit] =
            inventory_ink::leading_pair(width, crop.argb().iter().copied().map(&ink))?;
        let mark = Mark {
            left: symbol.columns.start,
            top: symbol.rows.start,
            width: symbol.columns.len(),
            height: symbol.rows.len(),
        };
        let overlap = symbol.rows.start.max(digit.rows.start)..symbol.rows.end.min(digit.rows.end);
        if digit.columns.start - symbol.columns.end > height / 2
            || digit.columns.len() > digit.rows.len()
            || overlap.len() * 3 < 2 * mark.height.max(digit.rows.len())
        {
            return None;
        }
        if !mark.matches(height, drawn) {
            return None;
        }
        let inside = |range: &Range<usize>| {
            range.start <= first_character.start as usize
                && first_character.end as usize <= range.end
        };
        (inside(&symbol.columns) || inside(&digit.columns)).then_some(Self {
            currency: symbol.columns.start as u32..symbol.columns.end as u32,
            first_character,
        })
    }
}

struct Mark {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Mark {
    fn matches(&self, line_height: usize, drawn: impl Fn(usize, usize) -> bool) -> bool {
        let (w, h) = (self.width, self.height);
        if h * 2 < line_height || self.left > h || 5 * w < 4 * h || 5 * w > 6 * h {
            return false;
        }
        let filled = |x, y| drawn(self.left + x, self.top + y);
        let centre = w * 2 / 5..w * 3 / 5;
        let middle = h / 3..h - h / 3;
        let hollow = middle
            .clone()
            .all(|y| centre.clone().all(|x| !filled(x, y)));
        let sides = [0..w / 3, w - w / 3..w];
        let ring = sides
            .iter()
            .all(|side| middle.clone().all(|y| side.clone().any(|x| filled(x, y))));
        let tips = [0..h / 6, h - h / 6..h].into_iter().all(|mut edge| {
            edge.any(|y| {
                sides.iter().all(|side| side.clone().any(|x| filled(x, y)))
                    && centre.clone().all(|x| !filled(x, y))
            })
        });
        let arcs = [0..h / 3, h - h / 3..h]
            .into_iter()
            .all(|mut band| band.any(|y| centre.clone().all(|x| filled(x, y))));
        let single_opening = centre.clone().all(|x| {
            (1..h)
                .filter(|&y| filled(x, y) && !filled(x, y - 1))
                .count()
                + usize::from(filled(x, 0))
                == 2
        });
        hollow && ring && tips && arcs && single_opening
    }
}
