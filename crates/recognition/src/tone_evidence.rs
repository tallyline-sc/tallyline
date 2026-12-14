// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent tone evidence for a prepared panel or a card within it.

use crate::panel_geometry::PreparedPanel;
use crate::panel_tone::{Histogram, PanelTone};
use std::ops::Range;

const MEDIAN_PER_MILLE: u32 = 500;

/// Half-open working-pixel bounds within an upright panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToneRegion {
    /// Left to right, relative to the panel.
    pub columns: Range<u32>,
    /// Top to bottom, relative to the panel.
    pub rows: Range<u32>,
}

impl ToneRegion {
    pub(crate) fn is_empty(&self) -> bool {
        self.columns.is_empty() || self.rows.is_empty()
    }

    /// Pairs row-major region offsets with their eligible panel indices.
    pub(crate) fn eligible_indices<'panel>(
        &self,
        panel: &'panel PreparedPanel,
    ) -> Option<impl Iterator<Item = (usize, usize)> + 'panel> {
        let raster = panel.raster();
        if self.is_empty() || self.columns.end > raster.width() || self.rows.end > raster.height() {
            return None;
        }
        let left = self.columns.start;
        let width = self.columns.len();
        let indices = self.rows.clone().flat_map(move |row| {
            let start = (row * raster.width() + left) as usize;
            start..start + width
        });
        Some(
            indices
                .enumerate()
                .filter(move |&(_, index)| panel.eligible(index)),
        )
    }
}

/// Unstretched region statistics with an independent stroke mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneEvidence {
    levels: PanelTone,
    median_saturation: u8,
    stroke_count: u32,
    saturated_strokes: u32,
}

impl ToneEvidence {
    /// Returns luma percentiles over eligible region pixels.
    #[must_use]
    pub const fn levels(self) -> PanelTone {
        self.levels
    }

    /// Returns the nearest-rank median HSV saturation on a 0 to 255 scale.
    #[must_use]
    pub const fn median_saturation(self) -> u8 {
        self.median_saturation
    }

    /// Returns the number of eligible stroke pixels, possibly zero.
    #[must_use]
    pub const fn stroke_count(self) -> u32 {
        self.stroke_count
    }

    /// Counts eligible stroke pixels with any RGB channel at maximum code.
    #[must_use]
    pub const fn saturated_strokes(self) -> u32 {
        self.saturated_strokes
    }
}

/// Measures unmasked pixels using one row-major stroke flag per region pixel.
/// Empty or invalid bounds, mismatched flags and wholly excluded regions yield no evidence.
#[must_use]
pub fn measure_tone(
    panel: &PreparedPanel,
    region: &ToneRegion,
    strokes: &[bool],
) -> Option<ToneEvidence> {
    let indices = region.eligible_indices(panel)?;
    if strokes.len() != region.columns.len() * region.rows.len() {
        return None;
    }
    let mut luma = Histogram::new();
    let mut saturation = Histogram::new();
    let mut stroke_count = 0;
    let mut saturated_strokes = 0;
    for (offset, index) in indices {
        let pixel = *panel.raster().argb().get(index)?;
        let (saturation_code, maximum) = saturation_and_value(pixel);
        luma.observe(pixel);
        saturation.observe_code(saturation_code);
        if *strokes.get(offset)? {
            stroke_count += 1;
            saturated_strokes += u32::from(maximum == u8::MAX);
        }
    }
    Some(ToneEvidence {
        levels: luma.measured()?,
        median_saturation: saturation.percentile(MEDIAN_PER_MILLE)?,
        stroke_count,
        saturated_strokes,
    })
}

pub(crate) fn saturation_and_value(pixel: u32) -> (u8, u8) {
    let [_, r, g, b] = pixel.to_be_bytes();
    let maximum = r.max(g).max(b);
    if maximum == 0 {
        return (0, 0);
    }
    let minimum = r.min(g).min(b);
    let chroma = u16::from(maximum - minimum);
    let value = u16::from(maximum);
    let code = ((chroma * u16::from(u8::MAX) + value / 2) / value) as u8;
    (code, maximum)
}
