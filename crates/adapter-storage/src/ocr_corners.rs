// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact IEEE 754 coordinates in the stored shop raster.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Corners([[u64; 2]; 4]);

impl From<[[f64; 2]; 4]> for Corners {
    fn from(points: [[f64; 2]; 4]) -> Self {
        Self(points.map(|pair| pair.map(f64::to_bits)))
    }
}

impl Corners {
    pub(crate) fn points(self) -> [[f64; 2]; 4] {
        self.0.map(|pair| pair.map(f64::from_bits))
    }
}
