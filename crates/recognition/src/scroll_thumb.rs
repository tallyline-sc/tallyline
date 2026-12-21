// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact positions in the scroll track of a rectified shop list.

use std::cmp::Ordering;

use crate::card_layout;

/// A thumb measured in the same units as its track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollThumb {
    top: u32,
    bottom: u32,
    track: u32,
}

impl ScrollThumb {
    /// Returns the start, exclusive end and track length in a common unit.
    #[must_use]
    pub const fn interval(self) -> [u32; 3] {
        [self.top, self.bottom, self.track]
    }

    /// Accepts a nonempty interval of edge coordinates relative to the track start.
    #[must_use]
    pub const fn new(top: u32, bottom: u32, track: u32) -> Option<Self> {
        if top < bottom && bottom <= track {
            Some(Self { top, bottom, track })
        } else {
            None
        }
    }

    pub(crate) fn by_start(self, other: Self) -> Ordering {
        self.compare(self.top, other, other.top)
    }

    pub(crate) fn ends_before(self, next: Self) -> bool {
        self.compare(self.bottom, next, next.top).is_lt()
    }

    /// Compares the next page start with a fractional location in this viewport.
    pub(crate) fn clears(self, next: Self, fraction: f64) -> bool {
        if self.compare(self.bottom, next, next.top).is_eq() {
            return true;
        }
        self.projected_side(fraction, next, next.top) == Some(Ordering::Less)
    }

    pub(crate) fn beyond(self, previous: Self, fraction: f64) -> bool {
        self.projected_side(fraction, previous, previous.bottom) == Some(Ordering::Greater)
    }

    fn projected_side(self, fraction: f64, other: Self, edge: u32) -> Option<Ordering> {
        let projected = f64::from(self.top) + fraction * f64::from(self.bottom - self.top);
        let distance = projected * f64::from(other.track) - f64::from(edge) * f64::from(self.track);
        let rounding = card_layout::edge_clearance(self.track) * f64::from(other.track);
        (distance.abs() > rounding).then(|| distance.total_cmp(&0.0))
    }

    pub(crate) fn extends(self, previous: Self) -> bool {
        self.compare(self.bottom, previous, previous.bottom).is_gt()
    }

    pub(crate) const fn at_start(self) -> bool {
        self.top == 0
    }

    pub(crate) const fn at_end(self) -> bool {
        self.bottom == self.track
    }

    fn compare(self, a: u32, other: Self, b: u32) -> Ordering {
        (u64::from(a) * u64::from(other.track)).cmp(&(u64::from(b) * u64::from(self.track)))
    }
}
