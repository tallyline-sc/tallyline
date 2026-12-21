// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference-bound comparison of observed values without changing Reports or confirmations.

use crate::api::model::{
    CargoDeviation, CargoRefusal, PriceAssessment, Report, ReportKey, ReportMembership, ReportRow,
    ReportState, StatusAssessment, StockAssessment,
};
use crate::assessment::ReferenceAge;
use crate::cargo_review::CargoReview;
use std::num::NonZeroU8;
use tallyline_recognition::api::CargoCheck;
use tallyline_recognition::api::model::StitchedScan;
use tallyline_reference_data::api::model::{
    EffectiveStaleness, PriceTolerance, PriorReference, ReferenceSnapshot, ScuTolerance,
};
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, Percent, PricePerScu, ScuQuantity, Timestamp,
};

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
        self.price_for(row.id(), row.commodity(), value)
    }

    /// Compares a working price before the observation belongs to a Report.
    #[must_use]
    pub fn observed_price(
        &self,
        commodity: CommodityId,
        value: PricePerScu,
    ) -> PriceAssessment<CommodityId> {
        self.price_for(commodity, commodity, value)
    }

    fn price_for<Id: Copy>(
        &self,
        id: Id,
        commodity: CommodityId,
        value: PricePerScu,
    ) -> PriceAssessment<Id> {
        let reference =
            self.snapshot
                .price_reference(self.key.terminal(), commodity, self.key.side());
        PriceAssessment::assess(
            id,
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
        self.stock_for(row.id(), row.commodity(), value)
    }

    /// Compares a working quantity before the observation belongs to a Report.
    #[must_use]
    pub fn observed_stock(
        &self,
        commodity: CommodityId,
        value: ScuQuantity,
    ) -> StockAssessment<CommodityId> {
        self.stock_for(commodity, commodity, value)
    }

    fn stock_for<Id: Copy>(
        &self,
        id: Id,
        commodity: CommodityId,
        value: ScuQuantity,
    ) -> StockAssessment<Id> {
        StockAssessment::assess(
            id,
            value,
            self.prior_for(commodity),
            self.stock_tolerance,
            self.now,
            self.staleness,
        )
    }

    /// Compares an independently resolved status code against the side-specific prior.
    #[must_use]
    pub fn status(&self, row: &ReportRow, value: NonZeroU8) -> StatusAssessment {
        self.status_for(row.id(), row.commodity(), value)
    }

    /// Compares the explicit status of a commodity on a saved OCR worksheet.
    #[must_use]
    pub fn observed_status(
        &self,
        commodity: CommodityId,
        value: NonZeroU8,
    ) -> StatusAssessment<CommodityId> {
        self.status_for(commodity, commodity, value)
    }

    fn status_for<Id: Copy>(
        &self,
        id: Id,
        commodity: CommodityId,
        value: NonZeroU8,
    ) -> StatusAssessment<Id> {
        let prior = self.prior_for(commodity);
        let reference = prior.and_then(|prior| prior.values().status);
        let observed = prior
            .filter(|_| reference.is_some())
            .map(PriorReference::modified_at);
        let age = ReferenceAge::new(observed, self.now, self.staleness);
        StatusAssessment::assess(id, value, reference, age)
    }

    /// Binds a read-only size review to the Draft and its supplied scans.
    ///
    /// # Errors
    /// Requires an editable Draft, matching sources and a selectable terminal.
    pub fn cargo_review<'draft>(
        &'draft self,
        draft: &'draft Report,
        membership: ReportMembership<'_>,
        stitched: &'draft StitchedScan<'draft>,
    ) -> Result<CargoReview<'draft, 'a>, CargoRefusal> {
        if draft.state() != ReportState::Draft || membership.require_draft().is_err() {
            return Err(CargoRefusal::NotDraft);
        }
        let group = membership.group();
        if draft.id() != membership.id()
            || draft.key() != self.key
            || group
                .scans()
                .any(|source| draft.observed_at() > source.time())
            || group.resolved_key() != Ok(Some(self.key))
            || !group.matches_sources(self.key, stitched)
        {
            return Err(CargoRefusal::WrongGroup);
        }
        let check = CargoCheck::for_terminal(
            self.snapshot,
            self.snapshot.environment(),
            self.key.terminal(),
        )
        .ok_or(CargoRefusal::Unavailable)?;
        Ok(CargoReview::new(self, draft, stitched, check))
    }

    /// Compares the sizes selected for inclusion in this row, skipping omitted or empty sets.
    #[must_use]
    pub fn cargo(
        &self,
        row: &ReportRow,
        included: Option<&[ContainerSize]>,
    ) -> Option<CargoDeviation<'a>> {
        self.cargo_for(row.id(), row.commodity(), included?)
    }

    /// Compares the chosen sizes on an OCR card using the commodity as the row identity.
    #[must_use]
    pub fn observed_cargo(
        &self,
        commodity: CommodityId,
        sizes: &[ContainerSize],
    ) -> Option<CargoDeviation<'a, CommodityId>> {
        self.cargo_for(commodity, commodity, sizes)
    }

    fn cargo_for<Id: Copy>(
        &self,
        id: Id,
        commodity: CommodityId,
        sizes: &[ContainerSize],
    ) -> Option<CargoDeviation<'a, Id>> {
        if sizes.is_empty() {
            return None;
        }
        let prior = self
            .snapshot
            .cargo_reference(self.key.terminal(), commodity, self.key.side());
        Some(CargoDeviation::assess(
            id,
            sizes,
            prior,
            self.now,
            self.staleness,
        ))
    }

    pub(crate) fn prior(&self, row: &ReportRow) -> Option<PriorReference<'a>> {
        self.prior_for(row.commodity())
    }

    fn prior_for(&self, commodity: CommodityId) -> Option<PriorReference<'a>> {
        self.snapshot
            .prior_reference(self.key.terminal(), commodity, self.key.side())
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
