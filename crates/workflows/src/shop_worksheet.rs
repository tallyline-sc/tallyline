// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit, in-memory choices on a checked set of shop readings.

use crate::draft_evidence::{Choices, DraftEvidence, DraftPage, ShopValue};
use crate::group_review::GroupReview;
use crate::observed_commodity::ObservedCard;
use crate::shop_comparison::{Comparisons, ShopComparison};
use std::collections::HashMap;
use std::sync::Arc;
use tallyline_recognition::api::model::FieldSource;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::model::{GroupingWindow, ReportGroup, ReportKey};
use tallyline_reporting::api::{ManualReviewer, RepositoryError};
use tallyline_shared_kernel::api::model::{CommodityId, PricePerScu, ScuQuantity, Timestamp};

#[derive(Debug)]
struct Row {
    index: usize,
    choices: Choices,
    comparison: Option<Box<CachedComparison>>,
}

#[derive(Debug)]
struct CachedComparison {
    policy: ManualReviewer,
    entered_price: Option<PricePerScu>,
    entered_stock: Option<ScuQuantity>,
    result: ShopComparison,
}

/// Local field choices tied to the original group and its contributing cards.
#[derive(Debug)]
pub struct ShopWorksheet {
    key: ReportKey,
    snapshot: Arc<ReferenceSnapshot>,
    now: Timestamp,
    window: GroupingWindow,
    group: Arc<ReportGroup>,
    review: Arc<GroupReview>,
    originals: Option<Arc<[DraftPage]>>,
    rows: HashMap<CommodityId, Row>,
}

impl ShopWorksheet {
    pub(crate) fn new(
        key: ReportKey,
        window: GroupingWindow,
        group: ReportGroup,
        review: GroupReview,
        originals: Option<Arc<[DraftPage]>>,
        snapshot: Arc<ReferenceSnapshot>,
        now: Timestamp,
    ) -> Self {
        let rows = review
            .observations()
            .iter()
            .enumerate()
            .filter_map(|(index, observed)| {
                let id = observed.name().unique()?;
                if review.repeated_cards().contains(&id) {
                    return None;
                }
                Some((
                    id,
                    Row {
                        index,
                        choices: Choices::default(),
                        comparison: None,
                    },
                ))
            })
            .collect();
        Self {
            key,
            snapshot,
            now,
            window,
            group: Arc::new(group),
            review: Arc::new(review),
            originals,
            rows,
        }
    }

    /// Identifies the terminal, trade side and game channel.
    #[must_use]
    pub const fn key(&self) -> ReportKey {
        self.key
    }

    /// Retains capture membership and the original observation time.
    #[must_use]
    pub fn group(&self) -> &ReportGroup {
        &self.group
    }

    /// Returns the unchanged readings, including alternatives and omissions.
    #[must_use]
    pub fn review(&self) -> &GroupReview {
        &self.review
    }

    /// Requires every masked source and an unambiguous card identity on each page.
    #[must_use]
    pub fn draft_evidence(&self) -> Option<DraftEvidence> {
        if !self.review.repeated_cards().is_empty() {
            return None;
        }
        Some(DraftEvidence {
            pages: Arc::clone(self.originals.as_ref()?),
            key: self.key,
            window: self.window,
            group: Arc::clone(&self.group),
            review: Arc::clone(&self.review),
            choices: self
                .rows
                .iter()
                .map(|(&id, row)| (id, row.choices))
                .collect(),
        })
    }

    /// Returns whether this commodity has a single identity on each of its pages.
    #[must_use]
    pub fn selectable(&self, id: CommodityId) -> bool {
        self.rows.contains_key(&id)
    }

    /// Compares chosen amounts at group assessment time under the current review policy.
    ///
    /// # Errors
    /// Refuses a channel mapping that no longer matches the original snapshot.
    pub fn compare(
        &mut self,
        id: CommodityId,
        policy: &ManualReviewer,
    ) -> Result<Option<&ShopComparison>, RepositoryError> {
        let Some(row) = self.rows.get_mut(&id) else {
            return Ok(None);
        };
        let price = row.choices.price.map(|value| value.value);
        let stock = row.choices.stock.map(|value| value.value);
        if price.is_none() && stock.is_none() {
            return Ok(None);
        }
        if row.comparison.as_ref().is_none_or(|last| {
            last.policy != *policy || last.entered_price != price || last.entered_stock != stock
        }) {
            let checks = Comparisons::new(self.key, policy, &self.snapshot, self.now)?;
            row.comparison = Some(Box::new(CachedComparison {
                policy: policy.clone(),
                entered_price: price,
                entered_stock: stock,
                result: checks.row(id, price, stock),
            }));
        }
        Ok(row.comparison.as_ref().map(|cached| &cached.result))
    }

    /// Sets or clears a typed price without attributing it to a card.
    #[must_use]
    pub fn correct_price(&mut self, id: CommodityId, value: Option<PricePerScu>) -> bool {
        if value.is_some_and(PricePerScu::is_zero) {
            return false;
        }
        let Some(row) = self.rows.get_mut(&id) else {
            return false;
        };
        row.choices.price = value.map(|value| ShopValue {
            value,
            source: None,
        });
        true
    }

    /// Sets or clears a typed stock quantity without attributing it to a card.
    #[must_use]
    pub fn correct_stock(&mut self, id: CommodityId, value: Option<ScuQuantity>) -> bool {
        let Some(row) = self.rows.get_mut(&id) else {
            return false;
        };
        row.choices.stock = value.map(|value| ShopValue {
            value,
            source: None,
        });
        true
    }

    /// Clears the selected price only if the action refers to its original card.
    #[must_use]
    pub fn clear_price(&mut self, id: CommodityId, source: FieldSource) -> bool {
        self.rows.get_mut(&id).is_some_and(|row| {
            row.choices
                .price
                .take_if(|v| v.source == Some(source))
                .is_some()
        })
    }

    /// Clears the selected stock only if the action refers to its original card.
    #[must_use]
    pub fn clear_stock(&mut self, id: CommodityId, source: FieldSource) -> bool {
        self.rows.get_mut(&id).is_some_and(|row| {
            row.choices
                .stock
                .take_if(|v| v.source == Some(source))
                .is_some()
        })
    }

    /// Returns only an explicitly chosen price.
    #[must_use]
    pub fn price(&self, id: CommodityId) -> Option<ShopValue<PricePerScu>> {
        self.rows.get(&id)?.choices.price
    }

    /// Returns only an explicitly chosen stock quantity.
    #[must_use]
    pub fn stock(&self, id: CommodityId) -> Option<ShopValue<ScuQuantity>> {
        self.rows.get(&id)?.choices.stock
    }

    /// Selects one positive literal price if the card belongs to this commodity.
    #[must_use]
    pub fn choose_price(&mut self, id: CommodityId, source: FieldSource) -> bool {
        let Some((row, card)) = self.card(id, source) else {
            return false;
        };
        let Ok(value) = card.numbers().literal_price() else {
            return false;
        };
        if value.is_zero() {
            return false;
        }
        row.choices.price = Some(ShopValue {
            value,
            source: Some(source),
        });
        true
    }

    /// Selects a literal quantity, including zero, from this commodity's card.
    #[must_use]
    pub fn choose_stock(&mut self, id: CommodityId, source: FieldSource) -> bool {
        let Some((row, card)) = self.card(id, source) else {
            return false;
        };
        let Ok(value) = card.numbers().literal_quantity() else {
            return false;
        };
        row.choices.stock = Some(ShopValue {
            value,
            source: Some(source),
        });
        true
    }

    fn card(&mut self, id: CommodityId, source: FieldSource) -> Option<(&mut Row, &ObservedCard)> {
        let row = self.rows.get_mut(&id)?;
        let card = self
            .review
            .observations()
            .get(row.index)?
            .cards()
            .iter()
            .find(|card| card.source() == source)?;
        Some((row, card))
    }
}
