// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decisions over one field from the same commodity and report group.

use std::time::Duration;

use crate::card_field::CardField;
use crate::confidence::{Confidence, SendThreshold};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::Timestamp;

const MINIMUM_GAP: Duration = Duration::from_secs(60);

/// How the original readings relate to one another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDecision {
    /// All original observations have the same value.
    Consistent,
    /// The latest reading requires confirmation.
    Superseded,
    /// A disagreement requires selection between the alternatives.
    Ambiguous,
}

/// Invalid input to field comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StitchError {
    /// No complete card supplied a reading.
    Empty,
    /// A zero identifier cannot identify a commodity.
    UnresolvedCommodity,
    /// The readings do not describe the same resolved commodity.
    DifferentCommodity,
    /// A capture supplied the same field more than once.
    DuplicateCapture,
}

/// Original observations and their combined assessment.
#[derive(Debug, PartialEq)]
pub struct StitchedField<T> {
    observations: Vec<CardField<T>>,
    decision: FieldDecision,
    confidence: Confidence,
}

impl<T> StitchedField<T> {
    /// Returns the reason for the combined assessment.
    #[must_use]
    pub const fn decision(&self) -> FieldDecision {
        self.decision
    }

    /// Returns the proposed value under the combined confidence and decision.
    #[must_use]
    pub fn proposal(&self) -> Option<&T> {
        match self.decision {
            FieldDecision::Ambiguous => None,
            FieldDecision::Consistent | FieldDecision::Superseded => {
                self.observations.last().map(CardField::value)
            }
        }
    }

    /// Suggests the unique card farthest from the viewport edges for manual selection.
    #[must_use]
    pub fn suggestion(&self) -> Option<&CardField<T>> {
        if self.decision != FieldDecision::Ambiguous {
            return None;
        }
        let best = self
            .observations
            .iter()
            .max_by(|a, b| a.source().clearance.total_cmp(&b.source().clearance))?;
        let mut tied = self.observations.iter().filter(|other| {
            best.source().clearance - other.source().clearance
                <= best.source().rounding + other.source().rounding
        });
        tied.nth(1).is_none().then_some(best)
    }

    /// Returns the original evidence with its individual scores for review.
    #[must_use]
    pub fn observations(&self) -> &[CardField<T>] {
        &self.observations
    }

    /// Returns the combined confidence.
    #[must_use]
    pub const fn confidence(&self) -> Confidence {
        self.confidence
    }
}

/// Compares supplied field readings within one report group.
///
/// # Errors
/// Refuses empty input, zero identifiers, different commodities and repeated captures.
pub fn stitch_field<T: Eq>(
    mut observations: Vec<CardField<T>>,
    threshold: SendThreshold,
) -> Result<StitchedField<T>, StitchError> {
    observations
        .sort_unstable_by_key(|reading| (certain_time(reading), reading.source().capture()));
    let (first, rest) = observations.split_first().ok_or(StitchError::Empty)?;
    validate(first, rest)?;
    let lowest = rest.iter().fold(first.confidence(), |lowest, other| {
        lowest.lower(other.confidence())
    });
    let (decision, confidence) = if rest.iter().all(|reading| reading.value() == first.value()) {
        (FieldDecision::Consistent, lowest)
    } else if threshold.permits(lowest)
        && observations
            .iter()
            .all(|reading| certain_time(reading).is_some())
        && observations.array_windows().all(separated)
    {
        (FieldDecision::Superseded, Confidence::CONFIRM)
    } else {
        (FieldDecision::Ambiguous, lowest.lower(Confidence::SELECT))
    };
    Ok(StitchedField {
        observations,
        decision,
        confidence,
    })
}

fn validate<T>(first: &CardField<T>, rest: &[CardField<T>]) -> Result<(), StitchError> {
    if first.commodity().0 == 0 || rest.iter().any(|reading| reading.commodity().0 == 0) {
        return Err(StitchError::UnresolvedCommodity);
    }
    if rest
        .iter()
        .any(|reading| reading.commodity() != first.commodity())
    {
        return Err(StitchError::DifferentCommodity);
    }
    let mut seen = std::collections::HashSet::from([first.source().capture()]);
    if rest
        .iter()
        .any(|reading| !seen.insert(reading.source().capture()))
    {
        return Err(StitchError::DuplicateCapture);
    }
    Ok(())
}

fn certain_time<T>(reading: &CardField<T>) -> Option<Timestamp> {
    match reading.source().instant() {
        CaptureInstant::Certain(time) => Some(time),
        CaptureInstant::Uncertain(_) => None,
    }
}

/// Checks adjacent changes, which include the shortest gap between different values.
fn separated<T: Eq>([first, second]: &[CardField<T>; 2]) -> bool {
    first.value() == second.value()
        || certain_time(first)
            .zip(certain_time(second))
            .is_some_and(|(start, end)| {
                end.millis().abs_diff(start.millis()) >= MINIMUM_GAP.as_millis()
            })
}
