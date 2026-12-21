// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tone decisions relative to a supplied SDR reference for the same layout region.

use crate::confidence::Confidence;
use crate::tone_evidence::ToneEvidence;

const PER_MILLE: u16 = 1_000;

/// Comparison thresholds supplied by the layout calibration, with no user defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneLimits {
    /// Lowest raised p1 luma code.
    pub raised_black: u8,
    /// Largest compressed p99.5 minus p1 code range.
    pub compressed_range: u8,
    /// Highest p99.5 code consistent with the suspected PQ signature.
    pub reduced_white: u8,
    /// Largest retained fraction of SDR median saturation for suspected PQ, in thousandths.
    pub saturation_retained_per_mille: u16,
    /// Minimum increase in saturated stroke share above SDR, in thousandths.
    pub excess_clipping_per_mille: u16,
    /// Required eligible stroke count for both the reference and the observation.
    pub minimum_strokes: u32,
}

/// A comparison for one region and capture method, without a release calibration claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneProfile {
    reference: ToneEvidence,
    limits: ToneLimits,
}

/// LowContrastCapture subtypes describe pixel evidence, never the source transfer function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowContrastCapture {
    /// Elevated black point or compressed luminance range.
    LowContrast,
    /// Elevated black point with both depressed whites and a strong loss of saturation.
    PqSuspected,
}

/// Comparison of the saturated stroke share with its SDR baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeClipping {
    /// Fewer eligible strokes than required for a comparison.
    Unmeasured,
    /// The increase in saturated strokes stays below the profile limit.
    WithinLimit,
    /// The increase reaches the profile limit.
    ClippedHighlights,
}

/// Independent low-contrast and clipped-highlight evidence in one region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneFindings {
    low_contrast: Option<LowContrastCapture>,
    clipping: StrokeClipping,
}

impl ToneFindings {
    /// Returns the low-contrast subtype when present.
    #[must_use]
    pub const fn low_contrast(self) -> Option<LowContrastCapture> {
        self.low_contrast
    }

    /// Returns the independent outcome of the stroke comparison.
    #[must_use]
    pub const fn clipping(self) -> StrokeClipping {
        self.clipping
    }

    /// Returns whether status colour must abstain and tab colour needs text support.
    #[must_use]
    pub const fn requires_text_witness(self) -> bool {
        !matches!(self.clipping, StrokeClipping::WithinLimit)
            || matches!(self.low_contrast, Some(LowContrastCapture::PqSuspected))
    }

    /// Caps raw and fused scores at confirmation on a finding without raising lower scores.
    /// Invalid scores or an incomplete assessment without a finding yield no confidence.
    #[must_use]
    pub fn cap_numeric_confidence(self, score: f64) -> Option<f64> {
        self.cap_numeric(Confidence::new(score)?)
            .map(Confidence::score)
    }

    pub(crate) fn cap_numeric(self, score: Confidence) -> Option<Confidence> {
        match (self.low_contrast, self.clipping) {
            (Some(_), _) | (None, StrokeClipping::ClippedHighlights) => {
                Some(score.lower(Confidence::CONFIRM))
            }
            (None, StrokeClipping::Unmeasured) => None,
            (None, StrokeClipping::WithinLimit) => Some(score),
        }
    }
}

impl ToneProfile {
    /// Binds an SDR baseline only if it is normal and both relative comparisons are possible.
    #[must_use]
    pub fn from_reference(reference: ToneEvidence, limits: ToneLimits) -> Option<Self> {
        let levels = reference.levels();
        if limits.minimum_strokes == 0
            || reference.stroke_count() < limits.minimum_strokes
            || reference.median_saturation() == 0
            || levels.black() >= limits.raised_black
            || levels.white() - levels.black() <= limits.compressed_range
            || levels.white() <= limits.reduced_white
            || limits.reduced_white < limits.raised_black
            || limits.saturation_retained_per_mille >= PER_MILLE
            || !(1..=PER_MILLE).contains(&limits.excess_clipping_per_mille)
        {
            return None;
        }
        let headroom = reference.stroke_count() - reference.saturated_strokes();
        if u64::from(headroom) * u64::from(PER_MILLE)
            < u64::from(reference.stroke_count()) * u64::from(limits.excess_clipping_per_mille)
        {
            return None;
        }
        Some(Self { reference, limits })
    }

    /// Assesses the corresponding region independently of stroke availability.
    #[must_use]
    pub fn assess(self, observed: ToneEvidence) -> ToneFindings {
        let levels = observed.levels();
        let raised = levels.black() >= self.limits.raised_black;
        let reduced = u32::from(observed.median_saturation()) * u32::from(PER_MILLE)
            <= u32::from(self.reference.median_saturation())
                * u32::from(self.limits.saturation_retained_per_mille);
        let low_contrast = if raised && levels.white() <= self.limits.reduced_white && reduced {
            Some(LowContrastCapture::PqSuspected)
        } else if raised || levels.white() - levels.black() <= self.limits.compressed_range {
            Some(LowContrastCapture::LowContrast)
        } else {
            None
        };
        let clipping = if observed.stroke_count() < self.limits.minimum_strokes {
            StrokeClipping::Unmeasured
        } else if self.excess_clipping(observed) {
            StrokeClipping::ClippedHighlights
        } else {
            StrokeClipping::WithinLimit
        };
        ToneFindings {
            low_contrast,
            clipping,
        }
    }

    fn excess_clipping(self, observed: ToneEvidence) -> bool {
        let current = u64::from(observed.stroke_count());
        let baseline = u64::from(self.reference.stroke_count());
        let actual = u64::from(observed.saturated_strokes()) * baseline;
        let expected = u64::from(self.reference.saturated_strokes()) * current;
        actual.saturating_sub(expected) * u64::from(PER_MILLE)
            >= u64::from(self.limits.excess_clipping_per_mille) * current * baseline
    }
}
