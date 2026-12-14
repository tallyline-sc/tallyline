// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Effective scores for assessed readings and the threshold for sending.

/// A finite reading confidence from zero to one.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Confidence(f64);

impl Confidence {
    pub(crate) const CORRECT: Self = Self(0.30);
    pub(crate) const CLEAN: Self = Self(0.95);
    pub(crate) const WITNESSED: Self = Self(0.85);
    pub(crate) const SELECT: Self = Self(0.60);
    pub(crate) const CONFIRM: Self = Self(0.75);

    /// Accepts only an effective score in the closed unit interval.
    #[must_use]
    pub fn new(score: f64) -> Option<Self> {
        (0.0..=1.0).contains(&score).then_some(Self(score))
    }

    pub(crate) fn lower(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// Returns the effective score.
    #[must_use]
    pub const fn score(self) -> f64 {
        self.0
    }
}

/// Minimum effective confidence for an unconfirmed reading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SendThreshold(Confidence);

impl Default for SendThreshold {
    fn default() -> Self {
        Self(Confidence(0.80))
    }
}

impl SendThreshold {
    /// Accepts thresholds from the default up to one.
    #[must_use]
    pub fn new(minimum: f64) -> Option<Self> {
        let minimum = Confidence::new(minimum)?;
        Self::default().permits(minimum).then_some(Self(minimum))
    }

    /// Tests only the confidence component of the send gate.
    #[must_use]
    pub fn permits(self, score: Confidence) -> bool {
        score >= self.0
    }
}
