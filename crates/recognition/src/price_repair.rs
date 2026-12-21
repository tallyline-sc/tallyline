// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price proposals for a single recognised field.

use crate::digit_evidence::DigitThreshold;
use crate::price_candidates::{Candidates, Refusal};
use crate::price_decision::{PriceDecision, PriceMatch, PriceObservation, PriceProposal};
use crate::text_height::TextSize;
use tallyline_reference_data::api::model::{
    PriceReference, PriceTolerance, ReferenceSnapshot, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{
    CommodityId, Percent, PricePerScu, TerminalId, TradeSide,
};

/// Prices for one selected terminal, side and mapped environment.
pub struct PriceCandidateEvaluator<'a> {
    snapshot: &'a ReferenceSnapshot,
    environment: UexEnvironment,
    terminal: TerminalId,
    side: TradeSide,
    threshold: DigitThreshold,
    tolerance: PriceTolerance,
}

impl<'a> PriceCandidateEvaluator<'a> {
    /// Binds references for a single report group.
    #[must_use]
    pub fn new(
        snapshot: &'a ReferenceSnapshot,
        environment: UexEnvironment,
        terminal: TerminalId,
        side: TradeSide,
    ) -> Self {
        Self {
            snapshot,
            environment,
            terminal,
            side,
            threshold: DigitThreshold::default(),
            tolerance: snapshot.effective_price_tolerance(None),
        }
    }

    /// Uses the supplied digit threshold for candidate generation and confidence.
    #[must_use]
    pub const fn with_digit_threshold(mut self, threshold: DigitThreshold) -> Self {
        self.threshold = threshold;
        self
    }

    /// Tightens the effective price band for this group.
    #[must_use]
    pub fn with_price_tolerance(mut self, percent: Percent) -> Self {
        self.tolerance = self.snapshot.effective_price_tolerance(Some(percent));
        self
    }

    /// Evaluates a price at its original digit positions.
    #[must_use]
    pub fn evaluate(&self, commodity: CommodityId, reading: PriceObservation<'_>) -> PriceDecision {
        if reading.size == TextSize::Unmeasured
            || self.environment != self.snapshot.environment()
            || self.snapshot.terminal(self.terminal).is_none()
            || self.snapshot.commodity(commodity).is_none()
        {
            return PriceDecision::Unreadable;
        }
        let candidates = match Candidates::from_reading(&reading, self.threshold) {
            Ok(candidates) => candidates,
            Err(Refusal::Limit) => return PriceDecision::LimitExceeded,
            Err(Refusal::Inconsistent) => return PriceDecision::Inconsistent(reading.size),
            Err(Refusal::Invalid) => return PriceDecision::Unreadable,
        };
        let prior = self
            .snapshot
            .price_reference(self.terminal, commodity, self.side);
        let (value, search) = match self.select(&candidates, prior) {
            Ok(choice) => choice,
            Err(decision) => return decision,
        };
        let Some(candidate) = candidates.candidate(value, search) else {
            return PriceDecision::Unreadable;
        };
        let comparison = if let (PriceMatch::OutOfTolerance, Some(prior)) = (search, prior) {
            match self.compare(value, prior) {
                Ok(result) => result,
                Err(decision) => return decision,
            }
        } else {
            search
        };
        let Some(confidence) = reading.tone.cap_numeric(candidate.confidence) else {
            return PriceDecision::Unreadable;
        };
        PriceDecision::Proposed(PriceProposal::new(
            value,
            candidate.basis,
            confidence,
            comparison,
            search,
            prior.map(PriceReference::source),
            reading.size,
        ))
    }

    fn compare(
        &self,
        value: PricePerScu,
        prior: PriceReference,
    ) -> Result<PriceMatch, PriceDecision> {
        let outside = value
            .difference(prior.value())
            .and_then(|delta| self.tolerance.exceeded_by(delta, prior.source()))
            .map_err(|_| PriceDecision::PrecisionUnavailable)?;
        Ok(if outside {
            PriceMatch::OutOfTolerance
        } else {
            PriceMatch::WithinTolerance
        })
    }

    fn select(
        &self,
        candidates: &Candidates,
        prior: Option<PriceReference>,
    ) -> Result<(PricePerScu, PriceMatch), PriceDecision> {
        let Some(prior) = prior else {
            return candidates
                .without_reference()
                .map(|value| (value, PriceMatch::NoReference));
        };
        let mut plausible = Vec::new();
        for &candidate in candidates.values.keys() {
            if self.compare(candidate, prior)? == PriceMatch::WithinTolerance {
                plausible.push(candidate);
            }
        }
        match plausible.as_slice() {
            [only] => Ok((*only, PriceMatch::WithinTolerance)),
            [] => candidates
                .original
                .map(|value| (value, PriceMatch::OutOfTolerance))
                .ok_or(PriceDecision::Unreadable),
            _ => Err(PriceDecision::Ambiguous(plausible)),
        }
    }
}
