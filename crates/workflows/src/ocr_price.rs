// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact comparison identity for explicitly confirmed major deviations.

use crate::api::model::{OcrDraft, OcrDraftError, OcrField, ShopComparison};
use crate::shop_comparison::Comparisons;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::{Deviation, PriceAssessment, ReportKey, StockAssessment};
use tallyline_shared_kernel::api::model::{
    CommodityId, PricePerScu, ScuQuantity, Timestamp, UexEnvironment,
};

/// Major deviation decision for one price.
pub type OcrPrice = OcrApproval<PricePerScu>;

/// Major deviation decision for one stock quantity.
pub type OcrStock = OcrApproval<ScuQuantity>;

/// The frozen comparison key and value for one major deviation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrApproval<T> {
    /// Terminal, side and launcher channel.
    pub key: ReportKey,
    /// UEX environment bound to the displayed pages.
    pub environment: UexEnvironment,
    /// Exact selected value and optional source.
    pub field: OcrField<T>,
}

impl<T: Copy + Eq> OcrApproval<T> {
    pub(crate) fn matches(
        &self,
        draft: &OcrDraft,
        field: Option<OcrField<T>>,
        row: &ShopComparison,
        value: Option<T>,
    ) -> bool {
        draft.key == self.key
            && draft.reference_environment() == Some(self.environment)
            && field == Some(self.field)
            && row.key == self.key
            && row.environment == self.environment
            && value == Some(self.field.value)
    }
}

impl OcrDraft {
    /// Tests the current comparison against the saved major decision for this exact choice.
    #[must_use]
    pub fn price_confirmed(&self, id: CommodityId, row: &ShopComparison) -> bool {
        let Some(approval) = self.review.major_prices.get(&id) else {
            return false;
        };
        approval.matches(
            self,
            self.choices.get(&id).and_then(|choice| choice.price),
            row,
            row.amount,
        ) && row
            .price()
            .is_some_and(|price| price.row() == id && price.deviation().is_some())
    }

    /// Checks the current quantity and comparison against a saved stock decision.
    #[must_use]
    pub fn stock_confirmed(&self, id: CommodityId, row: &ShopComparison) -> bool {
        let Some(approval) = self.review.major_stocks.get(&id) else {
            return false;
        };
        approval.matches(
            self,
            self.choices.get(&id).and_then(|choice| choice.stock),
            row,
            row.quantity,
        ) && row
            .stock()
            .is_some_and(|stock| stock.row() == id && stock.deviation().is_some())
    }

    pub(crate) fn current_comparisons<'a>(
        &self,
        policy: &ManualReviewer,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<Comparisons<'a>, OcrDraftError> {
        if self.reference_environment() != Some(snapshot.environment()) {
            return Err(OcrDraftError::Conflict);
        }
        Comparisons::new(self.key, policy, snapshot, now).map_err(|_| OcrDraftError::Conflict)
    }

    pub(crate) fn confirm_stock(
        &mut self,
        shown: StockAssessment<CommodityId>,
        policy: &ManualReviewer,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<(), OcrDraftError> {
        let id = shown.row();
        let field = self
            .choices
            .get(&id)
            .and_then(|choice| choice.stock)
            .ok_or(OcrDraftError::Invalid)?;
        let current =
            self.current_comparisons(policy, snapshot, now)?
                .row(id, None, Some(field.value));
        let stock = current.stock().ok_or(OcrDraftError::Invalid)?;
        if shown.deviation() != Some(Deviation::Major) || self.stock_confirmed(id, &current) {
            return Err(OcrDraftError::Invalid);
        }
        if stock.deviation() != shown.deviation()
            || stock.reference() != shown.reference()
            || stock.difference() != shown.difference()
            || stock.tolerance() != shown.tolerance()
            || stock.reference_outdated() != shown.reference_outdated()
        {
            return Err(OcrDraftError::Conflict);
        }
        self.review.major_stocks.insert(
            id,
            OcrStock {
                key: self.key,
                environment: snapshot.environment(),
                field,
            },
        );
        Ok(())
    }

    pub(crate) fn confirm_price(
        &mut self,
        shown: PriceAssessment<CommodityId>,
        policy: &ManualReviewer,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<(), OcrDraftError> {
        let id = shown.row();
        let field = self
            .choices
            .get(&id)
            .and_then(|choice| choice.price)
            .ok_or(OcrDraftError::Invalid)?;
        let current =
            self.current_comparisons(policy, snapshot, now)?
                .row(id, Some(field.value), None);
        let price = current.price().ok_or(OcrDraftError::Invalid)?;
        if shown.deviation() != Some(Deviation::Major) || self.price_confirmed(id, &current) {
            return Err(OcrDraftError::Invalid);
        }
        if price.deviation() != shown.deviation()
            || price.reference() != shown.reference()
            || price.reference_source() != shown.reference_source()
            || price.difference() != shown.difference()
            || price.tolerance() != shown.tolerance()
            || price.reference_outdated() != shown.reference_outdated()
        {
            return Err(OcrDraftError::Conflict);
        }
        self.review.major_prices.insert(
            id,
            OcrPrice {
                key: self.key,
                environment: snapshot.environment(),
                field,
            },
        );
        Ok(())
    }
}
