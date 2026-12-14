// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cohort eligibility for one frozen release layout.

use crate::numeric_profile::NumericProfile;
use crate::shop_profile::TerminalProfile;
use std::collections::{HashMap, HashSet};
use tallyline_game::api::model::GameVersion;
use tallyline_shared_kernel::api::model::{CaptureId, TradeSide, UexEnvironment};

/// Visual family of a supported commodities screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutTheme {
    /// Blue panel with all-capital lettering.
    Blue,
    /// Orange panel with rounded mixed-case lettering.
    Orange,
    /// Grey and teal panel with a narrower shop.
    GreyTeal,
}

/// Release layout with explicit geometry, numeric rules and a digest of the complete profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileKey {
    layout: TerminalProfile,
    theme: LayoutTheme,
    numbers: NumericProfile,
    profile_sha256: [u8; 32],
}

impl ProfileKey {
    /// Binds the decoded settings to the supplied SHA-256 of the entire release profile.
    #[must_use]
    pub const fn new(
        layout: TerminalProfile,
        theme: LayoutTheme,
        numbers: NumericProfile,
        profile_sha256: [u8; 32],
    ) -> Self {
        Self {
            layout,
            theme,
            numbers,
            profile_sha256,
        }
    }
}

/// Ground truth status of the corpus entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verification {
    /// Checked against the original capture.
    Verified,
    /// Ground truth remains unconfirmed.
    Unverified,
}

/// Version-cap policy applied during measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasurementMode {
    /// The version cap was disabled for evaluation.
    Uncapped,
    /// The cap could conceal confident errors.
    Capped,
}

/// A non-empty set of measured fields, including confident errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldCounts {
    correct: u32,
    total: u32,
    silently_wrong: u32,
}

/// A field count or baseline contradicts its denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCounts;

impl FieldCounts {
    /// Counts correct and confidently wrong fields among all expected fields.
    ///
    /// # Errors
    /// Requires a positive denominator and disjoint counts within that total.
    pub fn new(correct: u32, total: u32, silently_wrong: u32) -> Result<Self, InvalidCounts> {
        if total == 0 || correct > total || silently_wrong > total - correct {
            return Err(InvalidCounts);
        }
        Ok(Self {
            correct,
            total,
            silently_wrong,
        })
    }
}

/// Frozen field accuracy tied to the measured layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrozenBaseline {
    pub(crate) profile: ProfileKey,
    correct: u32,
    total: u32,
}

impl FrozenBaseline {
    /// Binds the baseline ratio without rounding it to a percentage.
    ///
    /// # Errors
    /// Requires measured fields and a correct count no larger than their total.
    pub fn new(profile: ProfileKey, correct: u32, total: u32) -> Result<Self, InvalidCounts> {
        FieldCounts::new(correct, total, 0)?;
        Ok(Self {
            profile,
            correct,
            total,
        })
    }
}

/// Identity and ground truth of one corpus image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpusCapture<'a> {
    id: CaptureId,
    environment: UexEnvironment,
    version: Option<GameVersion<'a>>,
    side: TradeSide,
    verification: Verification,
}

impl<'a> CorpusCapture<'a> {
    /// Associates an original image with its corpus metadata, including a possibly unknown version.
    #[must_use]
    pub const fn new(
        id: CaptureId,
        environment: UexEnvironment,
        version: Option<GameVersion<'a>>,
        side: TradeSide,
        verification: Verification,
    ) -> Self {
        Self {
            id,
            environment,
            version,
            side,
            verification,
        }
    }

    /// Records a run against this image, with absent counts for an incomplete run.
    #[must_use]
    pub const fn measure(
        self,
        profile: ProfileKey,
        mode: MeasurementMode,
        fields: Option<FieldCounts>,
    ) -> Measurement<'a> {
        Measurement {
            capture: self,
            profile,
            mode,
            fields,
        }
    }
}

/// Offline evaluation result of one corpus capture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement<'a> {
    capture: CorpusCapture<'a>,
    profile: ProfileKey,
    mode: MeasurementMode,
    fields: Option<FieldCounts>,
}

/// Evidence that cannot be counted without changing its meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluationError {
    /// The measured field total exceeds the supported range.
    CountOverflow,
    /// A single image would count more than once for the layout.
    DuplicateCapture,
}

#[derive(Clone, Copy, Default)]
struct Cohort {
    buy: bool,
    sell: bool,
    disqualified: bool,
    correct: u64,
    total: u64,
}

impl Cohort {
    fn including(mut self, sample: &Measurement<'_>) -> Result<Self, EvaluationError> {
        let Some(fields) = sample.fields else {
            self.disqualified = true;
            return Ok(self);
        };
        self.disqualified |= sample.mode == MeasurementMode::Capped || fields.silently_wrong != 0;
        match sample.capture.side {
            TradeSide::Buy => self.buy = true,
            TradeSide::Sell => self.sell = true,
        }
        self.correct = self
            .correct
            .checked_add(u64::from(fields.correct))
            .ok_or(EvaluationError::CountOverflow)?;
        self.total = self
            .total
            .checked_add(u64::from(fields.total))
            .ok_or(EvaluationError::CountOverflow)?;
        Ok(self)
    }

    fn accepts(&self, baseline: &FrozenBaseline) -> bool {
        !self.disqualified
            && self.buy
            && self.sell
            && u128::from(self.correct) * u128::from(baseline.total)
                >= u128::from(self.total) * u128::from(baseline.correct)
    }
}

type Groups<'a> = HashMap<GameVersion<'a>, Cohort>;

#[derive(Default)]
pub(crate) struct Validated<'a> {
    pub(crate) live: HashSet<GameVersion<'a>>,
    pub(crate) ptu: HashSet<GameVersion<'a>>,
}

pub(crate) fn qualifying<'a>(
    baseline: &FrozenBaseline,
    measurements: &[Measurement<'a>],
) -> Result<Validated<'a>, EvaluationError> {
    let mut seen = HashSet::new();
    let mut live = Groups::new();
    let mut ptu = Groups::new();
    for sample in measurements {
        let capture = sample.capture;
        let Some(version) = capture.version else {
            continue;
        };
        if capture.verification != Verification::Verified || sample.profile != baseline.profile {
            continue;
        }
        if !seen.insert(capture.id) {
            return Err(EvaluationError::DuplicateCapture);
        }
        let groups = match capture.environment {
            UexEnvironment::Live => &mut live,
            UexEnvironment::Ptu => &mut ptu,
        };
        let group = groups.entry(version).or_default();
        *group = group.including(sample)?;
    }
    let accepted = |groups: Groups<'a>| {
        groups
            .into_iter()
            .filter_map(|(version, group)| group.accepts(baseline).then_some(version))
            .collect()
    };
    Ok(Validated {
        live: accepted(live),
        ptu: accepted(ptu),
    })
}
