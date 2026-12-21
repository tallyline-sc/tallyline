// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared local reference checks for working and saved shop values.

use crate::ocr_draft::OcrDraft;
use std::collections::BTreeMap;
use std::num::NonZeroU8;
use tallyline_capture::api::model::FrozenAssignment;
use tallyline_reference_data::api::model::{
    PriorReference, PriorReferenceSource, ReferenceSnapshot,
};
use tallyline_reporting::api::model::{
    Deviation, PriceAssessment, ReportKey, StatusAssessment, StockAssessment,
};
use tallyline_reporting::api::{DeviationAssessor, ManualReviewer, RepositoryError};
use tallyline_shared_kernel::api::model::{CommodityId, PricePerScu, ScuQuantity, Timestamp};

/// Read-only comparison of selected amounts with a local reference snapshot.
#[derive(Debug)]
pub struct ShopComparison {
    pub(crate) key: ReportKey,
    pub(crate) environment: tallyline_shared_kernel::api::model::UexEnvironment,
    pub(crate) amount: Option<PricePerScu>,
    pub(crate) quantity: Option<ScuQuantity>,
    source: Option<PriorReferenceSource>,
    price: Option<PriceAssessment<CommodityId>>,
    stock: Option<StockAssessment<CommodityId>>,
    status: Option<StatusAssessment<CommodityId>>,
    sizes: Option<Deviation>,
}

impl ShopComparison {
    /// Returns the origin of a terminal prior, absent for a commodity average alone.
    #[must_use]
    pub const fn source(&self) -> Option<PriorReferenceSource> {
        self.source
    }

    /// Returns the display level for a chosen size set, accounting for reference age.
    #[must_use]
    pub const fn sizes(&self) -> Option<Deviation> {
        self.sizes
    }

    /// Returns the comparison for an explicit inventory status.
    #[must_use]
    pub const fn status(&self) -> Option<StatusAssessment<CommodityId>> {
        self.status
    }

    /// Returns the working price comparison, if a price was chosen.
    #[must_use]
    pub const fn price(&self) -> Option<PriceAssessment<CommodityId>> {
        self.price
    }

    /// Returns the working quantity comparison, including an explicit zero.
    #[must_use]
    pub const fn stock(&self) -> Option<StockAssessment<CommodityId>> {
        self.stock
    }
}

pub(crate) struct Comparisons<'a> {
    assessor: DeviationAssessor<'a>,
    snapshot: &'a ReferenceSnapshot,
    key: ReportKey,
}

impl<'a> Comparisons<'a> {
    pub(crate) fn new(
        key: ReportKey,
        policy: &ManualReviewer,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<Self, RepositoryError> {
        Ok(Self {
            assessor: policy.deviations(key, snapshot, now)?,
            snapshot,
            key,
        })
    }

    pub(crate) fn contains_status(&self, value: NonZeroU8) -> bool {
        self.snapshot
            .status_levels()
            .is_some_and(|levels| levels.contains(self.key.side(), value))
    }

    pub(crate) fn status(
        &self,
        id: CommodityId,
        value: NonZeroU8,
    ) -> StatusAssessment<CommodityId> {
        self.assessor.observed_status(id, value)
    }

    pub(crate) fn row(
        &self,
        id: CommodityId,
        price: Option<PricePerScu>,
        stock: Option<ScuQuantity>,
    ) -> ShopComparison {
        let prior = self
            .snapshot
            .prior_reference(self.key.terminal(), id, self.key.side());
        ShopComparison {
            key: self.key,
            environment: self.snapshot.environment(),
            amount: price,
            quantity: stock,
            status: None,
            sizes: None,
            source: prior.map(PriorReference::source),
            stock: stock.map(|value| self.assessor.observed_stock(id, value)),
            price: price.map(|value| self.assessor.observed_price(id, value)),
        }
    }
}

impl<I> OcrDraft<I> {
    /// Returns the common frozen UEX environment of all pages on the saved channel.
    #[must_use]
    pub fn reference_environment(
        &self,
    ) -> Option<tallyline_shared_kernel::api::model::UexEnvironment> {
        let FrozenAssignment::Bound { environment, .. } = self.pages.first()?.image.assignment()
        else {
            return None;
        };
        self.pages.iter().all(|page| {
            matches!(page.image.assignment(), FrozenAssignment::Bound { channel, environment: actual, .. }
                if channel == self.key.environment() && actual == environment)
        }).then_some(environment)
    }
}

impl OcrDraft {
    /// Compares only the saved decisions, preserving typed values and explicit zero stock.
    ///
    /// # Errors
    /// Refuses missing pages or a mismatch between the saved channels, mapping and snapshot.
    pub fn comparisons(
        &self,
        policy: &ManualReviewer,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<BTreeMap<CommodityId, ShopComparison>, RepositoryError> {
        if self.reference_environment() != Some(snapshot.environment()) {
            return Err(RepositoryError::Invalid);
        }
        let checks = Comparisons::new(self.key, policy, snapshot, now)?;
        let mut results = BTreeMap::new();
        for (&id, choices) in &self.choices {
            let price = choices.price.map(|field| field.value);
            let stock = choices.stock.map(|field| field.value);
            let sizes = self.selected_sizes(id);
            if price.is_some() || stock.is_some() || sizes.is_some() || choices.status.is_some() {
                let mut row = checks.row(id, price, stock);
                row.status = choices
                    .status
                    .filter(|&code| checks.contains_status(code))
                    .map(|code| checks.status(id, code));
                row.sizes = sizes
                    .and_then(|values| checks.assessor.observed_cargo(id, values))
                    .map(|assessment| assessment.display_deviation());
                results.insert(id, row);
            }
        }
        Ok(results)
    }
}
