// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference-bound comparison of observed values without changing Reports or confirmations.

use crate::api::model::{PriceAssessment, ReportKey, ReportRow, StatusAssessment, StockAssessment};
use crate::price_assessment::PriceReference;
use std::num::NonZeroU8;
use tallyline_reference_data::api::model::{
    EffectiveStaleness, PriceTolerance, PriorReference, ReferenceSnapshot, ScuTolerance,
};
use tallyline_shared_kernel::api::model::{Percent, PricePerScu, ScuQuantity, Timestamp};

/// Compares field values against one terminal, side, environment and assessment time.
pub struct DeviationAssessor<'a> {
    key: ReportKey,
    snapshot: &'a ReferenceSnapshot,
    now: Timestamp,
    price_tolerance: PriceTolerance,
    staleness: EffectiveStaleness,
    stock_tolerance: ScuTolerance,
}

impl<'a> DeviationAssessor<'a> {
    pub(crate) fn new(
        key: ReportKey,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
        price_tolerance_override: Option<Percent>,
        stock_tolerance: ScuTolerance,
    ) -> Self {
        Self {
            key,
            stock_tolerance,
            snapshot,
            now,
            price_tolerance: snapshot.effective_price_tolerance(price_tolerance_override),
            staleness: snapshot.effective_staleness(None),
        }
    }

    /// Compares the proposed price for this commodity without selecting or approving it.
    #[must_use]
    pub fn price(&self, row: &ReportRow, value: PricePerScu) -> PriceAssessment {
        let reference = self.prior(row).map(PriceReference::terminal).or_else(|| {
            self.snapshot
                .commodity(row.commodity())
                .and_then(|item| item.average_price(self.snapshot.environment(), self.key.side()))
                .map(PriceReference::average)
        });
        PriceAssessment::assess(
            row.id(),
            value,
            reference,
            self.price_tolerance,
            self.now,
            self.staleness,
        )
    }

    /// Compares the proposed inventory using the same quantity bands as manual review.
    #[must_use]
    pub fn stock(&self, row: &ReportRow, value: ScuQuantity) -> StockAssessment {
        StockAssessment::assess(
            row.id(),
            value,
            self.prior(row),
            self.stock_tolerance,
            self.now,
            self.staleness,
        )
    }

    /// Compares an independently resolved status code against the side-specific prior.
    #[must_use]
    pub fn status(&self, row: &ReportRow, value: NonZeroU8) -> StatusAssessment {
        let prior = self.prior(row);
        let reference = prior.and_then(|prior| prior.values().status);
        let age = prior
            .filter(|_| reference.is_some())
            .and_then(|prior| self.now.millis().checked_sub(prior.modified_at().millis()));
        StatusAssessment::assess(row.id(), value, reference, age, self.staleness.days())
    }

    pub(crate) fn prior(&self, row: &ReportRow) -> Option<PriorReference<'a>> {
        self.snapshot
            .prior_reference(self.key.terminal(), row.commodity(), self.key.side())
    }

    pub(crate) fn prices(&self, rows: &[ReportRow]) -> Vec<PriceAssessment> {
        rows.iter()
            .filter_map(|row| row.price().map(|value| self.price(row, value)))
            .collect()
    }

    pub(crate) fn stocks(&self, rows: &[ReportRow]) -> Vec<StockAssessment> {
        rows.iter()
            .filter_map(|row| row.stock().map(|value| self.stock(row, value)))
            .collect()
    }

    pub(crate) fn statuses(&self, rows: &[ReportRow]) -> Vec<StatusAssessment> {
        rows.iter()
            .filter_map(|row| row.status().map(|value| self.status(row, value)))
            .collect()
    }
}
