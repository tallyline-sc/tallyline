// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Limits and clockwise raster-edge geometry shared by local detector passes.

use tallyline_shared_kernel::api::model::ProjectiveMap;

pub(crate) const MAX_PER_RASTER: usize = 1_000;
pub(crate) const MAX_BYTES: usize = 4_096;

pub(crate) fn valid_corners(corners: [[f64; 2]; 4], dimensions: [u32; 2]) -> bool {
    let [a, b, c, d] = corners;
    a[0] < b[0]
        && d[0] < c[0]
        && a[1] < d[1]
        && b[1] < c[1]
        && ProjectiveMap::new(corners, dimensions, [1, 1]).is_ok()
}
