// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-space text measurements from independently located ink boundaries.

use std::ops::Range;

use crate::layout_refusal::LayoutRefusal;
use crate::numeric_reading::MAX_NUMBER_BYTES;
use crate::panel_geometry::{PreparedPanel, PreparedPanels};
use tallyline_shared_kernel::api::model::ProjectiveMap;

/// Vertical ink extent at one horizontal coordinate in a rectified panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphSpan {
    /// Interior column of the measured glyph.
    pub x: f64,
    /// Upper ink edge in working pixels.
    pub top: f64,
    /// Lower ink edge in working pixels.
    pub bottom: f64,
}

/// Legibility constraint before any confidence or evidence checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    /// Insufficient evidence to assess all required text.
    Unmeasured,
    /// Numeric suggestions require correction.
    TextTooSmall,
    /// Numeric suggestions require at least confirmation.
    SmallText,
    /// No extra restriction from the measured height.
    Normal,
}

struct TextLimits {
    correction_below: f64,
    confirmation_below: f64,
}

const LIMITS: TextLimits = TextLimits {
    correction_below: 6.,
    confirmation_below: 8.,
};

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Measurements {
    pub(crate) minimum: Option<f64>,
    missing: bool,
}

impl Measurements {
    pub(crate) fn observe(
        &mut self,
        panel: &PreparedPanel,
        bounds_at: impl Fn(f64) -> Range<f64>,
        spans: &[GlyphSpan],
    ) -> Result<(), LayoutRefusal> {
        if spans.len() > MAX_NUMBER_BYTES {
            return Err(LayoutRefusal::GlyphLimit);
        }
        self.missing |= spans.is_empty();
        for glyph in spans {
            let height = glyph
                .source_height(panel, &bounds_at(glyph.x))
                .ok_or(LayoutRefusal::Glyph)?;
            self.minimum = Some(self.minimum.map_or(height, |previous| previous.min(height)));
        }
        Ok(())
    }

    pub(crate) fn size(&self) -> TextSize {
        match self.minimum {
            Some(px) if px < LIMITS.correction_below => TextSize::TextTooSmall,
            Some(_) if self.missing => TextSize::Unmeasured,
            Some(px) if px < LIMITS.confirmation_below => TextSize::SmallText,
            Some(_) => TextSize::Normal,
            None => TextSize::Unmeasured,
        }
    }
}

/// Measures location glyphs independently of shop prices in the same capture.
///
/// # Errors
/// Refuses invalid ink coordinates or more than 128 spans.
pub fn location_text_size(
    panels: &PreparedPanels<impl Copy>,
    spans: &[GlyphSpan],
) -> Result<TextSize, LayoutRefusal> {
    let location = panels.location();
    let mut measurements = Measurements::default();
    measurements.observe(
        location,
        |_| 0.0..f64::from(location.raster().height()),
        spans,
    )?;
    Ok(measurements.size())
}

impl GlyphSpan {
    fn source_height(self, panel: &PreparedPanel, bounds: &Range<f64>) -> Option<f64> {
        if !(self.x > 0.
            && self.x < f64::from(panel.raster().width())
            && self.top > bounds.start
            && self.top < self.bottom
            && self.bottom < bounds.end)
        {
            return None;
        }
        self.projected_height(panel.transform())
    }

    /// Differences the projected endpoints algebraically to retain subpixel detail at large offsets.
    pub(crate) fn projected_height(self, transform: &ProjectiveMap) -> Option<f64> {
        let [dx, dy] = self.projected_delta(transform);
        let distance = dx.hypot(dy);
        (distance.is_finite() && distance > 0.).then_some(distance)
    }

    pub(crate) fn projected_delta(self, transform: &ProjectiveMap) -> [f64; 2] {
        let [horizontal, vertical, [g, h, k]] = transform.output_to_source_matrix();
        let base = g.mul_add(self.x, k);
        let divisor = h.mul_add(self.top, base) * h.mul_add(self.bottom, base);
        let displacement = |[a, b, c]: [f64; 3]| {
            b.mul_add(base, -h * a.mul_add(self.x, c)) * (self.bottom - self.top) / divisor
        };
        [displacement(horizontal), displacement(vertical)]
    }
}
