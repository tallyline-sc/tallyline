// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Limits and clockwise raster-edge geometry shared by local detector passes.

use tallyline_shared_kernel::api::model::ProjectiveMap;

pub(crate) const MAX_PER_RASTER: usize = 1_000;
pub(crate) const MAX_BYTES: usize = 4_096;

pub(crate) fn matches_label(text: &str, expected: &str) -> bool {
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b' ' | b'(' | b')'))
    {
        return false;
    }
    let mut observed = text.split_ascii_whitespace();
    expected.split(' ').all(|word| {
        observed
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(word))
    }) && observed.next().is_none()
}

/// Encloses a validated observation in whole raster pixels.
pub(crate) fn bounds(corners: [[f64; 2]; 4]) -> [u32; 4] {
    let [left, right] = extent(corners.map(|[x, _]| x));
    let [top, bottom] = extent(corners.map(|[_, y]| y));
    [left, top, right - left, bottom - top]
}

fn extent(axis: [f64; 4]) -> [u32; 2] {
    let low = axis.into_iter().fold(f64::INFINITY, f64::min);
    let high = axis.into_iter().fold(f64::NEG_INFINITY, f64::max);
    [low.floor() as u32, high.ceil() as u32]
}

pub(crate) fn valid_corners(corners: [[f64; 2]; 4], dimensions: [u32; 2]) -> bool {
    let [a, b, c, d] = corners;
    a[0] < b[0]
        && d[0] < c[0]
        && a[1] < d[1]
        && b[1] < c[1]
        && ProjectiveMap::new(corners, dimensions, [1, 1]).is_ok()
}
