// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source evidence in the displayed, rectified shop raster.

use crate::numeric_fields::FieldMatch;

/// One field and its supporting regions in the shop raster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShopField<T> {
    /// Suggested value or reason for review.
    pub value: T,
    /// All contributing boxes without a preferred candidate.
    pub regions: Vec<ShopRegion>,
}

/// Validated raster-edge coordinates of a detected line or measured strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShopRegion {
    corners: [[f64; 2]; 4],
    digit_height: Option<u32>,
}

impl ShopRegion {
    /// Checks the quadrilateral and digit height against the rectified shop dimensions.
    #[must_use]
    pub fn new(
        corners: [[f64; 2]; 4],
        digit_height: Option<u32>,
        dimensions: [u32; 2],
    ) -> Option<Self> {
        (crate::text_line::valid_corners(corners, dimensions)
            && digit_height.is_none_or(|height| height > 0 && height <= dimensions[1]))
        .then_some(Self {
            corners,
            digit_height,
        })
    }

    pub(crate) const fn from_observation(corners: [[f64; 2]; 4]) -> Self {
        Self {
            corners,
            digit_height: None,
        }
    }

    /// Returns the minimum measured digit height in whole shop pixels, if reliable.
    #[must_use]
    pub const fn digit_height(&self) -> Option<u32> {
        self.digit_height
    }

    /// Returns clockwise shop coordinates starting at the top left.
    #[must_use]
    pub const fn corners(&self) -> [[f64; 2]; 4] {
        self.corners
    }

    /// Returns x, y, width and height in pixels, rounding out to whole pixels.
    #[must_use]
    pub fn bounds(&self) -> [u32; 4] {
        crate::text_line::bounds(self.corners)
    }
}

impl<T> ShopField<T> {
    pub(crate) fn numeric<U>(
        value: T,
        observations: &FieldMatch<U>,
        heights: &[Option<u32>],
    ) -> Self {
        let candidates: &[_] = match observations {
            FieldMatch::Missing => &[],
            FieldMatch::Single(candidate) => std::slice::from_ref(candidate),
            FieldMatch::Ambiguous(candidates) => candidates.as_slice(),
        };
        let regions = candidates
            .iter()
            .map(|candidate| ShopRegion {
                corners: candidate.corners,
                digit_height: heights.get(candidate.line).copied().flatten(),
            })
            .collect();
        Self { value, regions }
    }
}
