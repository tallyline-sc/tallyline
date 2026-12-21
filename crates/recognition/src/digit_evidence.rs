// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reader probabilities for individual emitted digits.

/// A non-finite probability or one outside the permitted threshold range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDigitThreshold;

/// Minimum per-digit probability for a clean reading, default 0.80.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DigitThreshold(f32);

impl Default for DigitThreshold {
    fn default() -> Self {
        Self(0.80)
    }
}

impl DigitThreshold {
    /// Sets the minimum probability of each clean digit.
    ///
    /// # Errors
    /// Requires a finite probability in the closed interval 0.80 to 1.00.
    pub fn new(probability: f32) -> Result<Self, InvalidDigitThreshold> {
        (Self::default().0..=1.0)
            .contains(&probability)
            .then_some(Self(probability))
            .ok_or(InvalidDigitThreshold)
    }
}

/// Shape of one digit in the calibrated confusion set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitShape {
    /// Tall central hole.
    Zero,
    /// Lower hole.
    Six,
    /// Two holes.
    Eight,
    /// Upper hole.
    Nine,
}

impl DigitShape {
    pub(crate) const fn byte(self) -> u8 {
        match self {
            Self::Zero => b'0',
            Self::Six => b'6',
            Self::Eight => b'8',
            Self::Nine => b'9',
        }
    }
}

/// Supplied independent classification of a confusable digit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphJudgement {
    /// Several shapes fit, or the measurement is unreliable.
    Abstain,
    /// A single shape fits.
    Witness(DigitShape),
    /// No candidate has the observed shape.
    Veto,
}

/// Evidence aligned with one emitted digit in the original price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DigitEvidence {
    probability: f32,
    pub(crate) topology: GlyphJudgement,
}

impl DigitEvidence {
    /// Supplies a topology result at the same digit position.
    #[must_use]
    pub const fn with_topology(mut self, topology: GlyphJudgement) -> Self {
        self.topology = topology;
        self
    }

    pub(crate) fn uncertain(self, threshold: DigitThreshold) -> bool {
        self.probability < threshold.0
    }

    /// Accepts the maximum emitting-frame probability of this digit.
    #[must_use]
    pub fn new(probability: f32) -> Option<Self> {
        (0.0..=1.0).contains(&probability).then_some(Self {
            probability,
            topology: GlyphJudgement::Abstain,
        })
    }
}
