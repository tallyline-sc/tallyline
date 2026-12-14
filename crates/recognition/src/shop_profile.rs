// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inventory title positions and panel dimensions in a supplied layout.

use crate::anchor_evidence::TextAnchor;
use crate::anchor_label::AnchorLabel;
use tallyline_shared_kernel::api::model::ProjectiveMap;

type Point = [f64; 2];

/// Relative position of the shop title and allowed variation in the panel shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShopProfile(pub(crate) FrameProfile);

/// The field immediately below the inventory title, excluding any category selector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocationProfile(pub(crate) FrameProfile);

/// Independent layout measurements for the two inventory headings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalProfile {
    /// Shop panel including its inventory heading and tabs.
    pub shop: ShopProfile,
    /// First inventory selector under the other heading.
    pub location: LocationProfile,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameProfile {
    pub(crate) label: AnchorLabel,
    origin: Point,
    title_width: f64,
    aspect: f64,
    tolerance: f64,
}

/// Estimated side positions in decoded pixel-edge coordinates.
pub(crate) struct Estimate {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) margin: f64,
    pub(crate) slope: f64,
}

impl ShopProfile {
    /// Sets the title's upper left, its width and the shop size in common layout units.
    /// The fractional edge search and relative aspect tolerance must be positive and below one quarter.
    #[must_use]
    pub fn new(origin: Point, title_width: f64, dimensions: Point, tolerance: f64) -> Option<Self> {
        if !(0.0..dimensions[1]).contains(&origin[1]) {
            return None;
        }
        FrameProfile::new(
            AnchorLabel::ShopInventory,
            origin,
            title_width,
            dimensions,
            tolerance,
        )
        .map(Self)
    }
}

impl LocationProfile {
    /// Sets the title's left inset and rise above the field, its width and the field size in common units.
    /// The rise must be positive and the fractional tolerance strictly between zero and one quarter.
    #[must_use]
    pub fn new(
        [inset, rise]: Point,
        title_width: f64,
        dimensions: Point,
        tolerance: f64,
    ) -> Option<Self> {
        if rise / dimensions[1] <= 0. {
            return None;
        }
        FrameProfile::new(
            AnchorLabel::YourInventories,
            [inset, -rise],
            title_width,
            dimensions,
            tolerance,
        )
        .map(Self)
    }
}

impl FrameProfile {
    fn new(
        label: AnchorLabel,
        [x, y]: Point,
        title_width: f64,
        [width, height]: Point,
        tolerance: f64,
    ) -> Option<Self> {
        let aspect = width / height;
        let fraction = title_width / width;
        if !width.is_finite()
            || !height.is_finite()
            || !(aspect.is_finite() && aspect > 0. && fraction > 0.)
            || !(0.0..width).contains(&x)
            || !(y / height).is_finite()
            || !(title_width > 0. && x + title_width <= width)
            || !(tolerance > 0. && tolerance < 0.25)
        {
            return None;
        }
        Some(Self {
            label,
            origin: [x / width, y / height],
            title_width: fraction,
            aspect,
            tolerance,
        })
    }

    pub(crate) const fn aspect(self) -> f64 {
        self.aspect
    }

    pub(crate) fn aspect_from_title(self) -> f64 {
        self.aspect / (1. - self.origin[1])
    }

    pub(crate) fn estimate(self, title: TextAnchor) -> Option<Estimate> {
        let [[x, y], [right, end], _, _] = title.corners();
        let slope = (end - y) / (right - x);
        let width = (right - x) / self.title_width;
        let height = width / self.aspect;
        let [x_offset, y_offset] = self.origin;
        let left = x - width * x_offset;
        let top = y - height * y_offset + slope * (left - x);
        if ![width, height, left, top, slope]
            .into_iter()
            .all(f64::is_finite)
        {
            return None;
        }
        Some(Estimate {
            left,
            top,
            width,
            height,
            margin: self.tolerance,
            slope,
        })
    }

    pub(crate) fn matches_shape(self, corners: [Point; 4]) -> bool {
        let [a, b, c, d] = corners;
        if a[0] >= b[0] || d[0] >= c[0] || a[1] >= d[1] || b[1] >= c[1] {
            return false;
        }
        let aspect = (length(a, b) + length(d, c)) / (length(a, d) + length(b, c));
        (aspect / self.aspect - 1.).abs() <= self.tolerance
    }

    pub(crate) fn plausible(
        self,
        title: TextAnchor,
        corners: [Point; 4],
        raster: [u32; 2],
    ) -> bool {
        let Ok(map) = ProjectiveMap::new(corners, raster, [1, 1]) else {
            return false;
        };
        if !self.matches_shape(corners) {
            return false;
        }
        let [Some(a), Some(b), Some(c), Some(d)] =
            title.corners().map(|point| map.from_source(point))
        else {
            return false;
        };
        let [offset_x, offset_y] = self.origin;
        let placed = [a, b, c, d].into_iter().all(|[x, y]| match self.label {
            AnchorLabel::ShopInventory => x > 0. && x < 1. && y > 0. && y < 1.,
            AnchorLabel::YourInventories => {
                (-self.tolerance..=1. + self.tolerance).contains(&x) && y < 0.
            }
            AnchorLabel::Commodities | AnchorLabel::AvailableCargoSize => false,
        });
        let title_height = (d[1] - a[1]).max(c[1] - b[1]);
        let title_span = (b[0] - a[0]).min(c[0] - d[0]);
        placed
            && d[1] > a[1]
            && c[1] > b[1]
            && title_height < title_span * self.aspect
            && (a[0] - offset_x).abs() <= self.tolerance
            && (b[0] - a[0] - self.title_width).abs() <= self.tolerance
            && (a[1] - offset_y).abs() <= self.tolerance
            && (b[1] - a[1]).abs() <= self.tolerance
            && (d[0] - a[0]).abs() <= self.tolerance
            && (c[0] - b[0]).abs() <= self.tolerance
            && (c[1] - d[1]).abs() <= self.tolerance
    }
}

fn length([x, y]: Point, [u, v]: Point) -> f64 {
    (u - x).hypot(v - y)
}
