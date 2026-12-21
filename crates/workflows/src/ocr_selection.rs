// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Working amounts and their source on a saved OCR worksheet.

use crate::api::model::{
    OcrApproval, OcrCard, OcrChoices, OcrDraft, OcrDraftError, OcrField, OcrPage, OcrSource,
    ShopChoice,
};
use std::collections::BTreeMap;
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize, PricePerScu, ScuQuantity};

impl OcrCard {
    /// Returns the resolved commodity of an included card.
    #[must_use]
    pub fn commodity(&self) -> Option<CommodityId> {
        match self.choice {
            ShopChoice::Pending => self.row.commodity.value.unique(),
            ShopChoice::Selected(id) => Some(id),
            ShopChoice::Excluded => None,
        }
    }

    /// Returns a positive literal price supported by the displayed reading.
    #[must_use]
    pub fn selectable_price(&self) -> Option<PricePerScu> {
        let amount = self.numbers.literal_price().ok()?;
        (!amount.is_zero() && self.row.price.value == Ok(amount)).then_some(amount)
    }

    /// Returns a literal stock reading, including explicit zero.
    #[must_use]
    pub fn selectable_stock(&self) -> Option<ScuQuantity> {
        let amount = self.numbers.literal_quantity().ok()?;
        (self.row.quantity.value == Ok(amount)).then_some(amount)
    }
}

fn selected<T: Copy + Eq>(
    previous: Option<OcrField<T>>,
    source: OcrSource,
    value: Option<T>,
) -> Result<OcrField<T>, OcrDraftError> {
    let field = OcrField {
        source: Some(source),
        value: value.ok_or(OcrDraftError::Invalid)?,
    };
    (Some(field) != previous)
        .then_some(field)
        .ok_or(OcrDraftError::Invalid)
}

fn correction<T: Copy + Eq>(
    previous: Option<OcrField<T>>,
    value: Option<T>,
) -> Result<Option<OcrField<T>>, OcrDraftError> {
    if previous.map(|field| field.value) == value {
        return Err(OcrDraftError::Invalid);
    }
    Ok(value.map(|value| OcrField {
        value,
        source: None,
    }))
}

fn rebind<T: Copy + Eq>(
    approvals: &mut BTreeMap<CommodityId, OcrApproval<T>>,
    id: CommodityId,
    field: OcrField<T>,
) {
    if let Some(approval) = approvals.get_mut(&id) {
        if approval.field.value == field.value {
            approval.field = field;
        } else {
            approvals.remove(&id);
        }
    }
}

impl<I> OcrDraft<I> {
    /// Returns only the sizes on the chosen original card for this commodity.
    #[must_use]
    pub fn selected_sizes(&self, id: CommodityId) -> Option<&[ContainerSize]> {
        let row = self.choices.get(&id)?;
        let source = row.sizes.filter(|source| row.sources.contains(source))?;
        Self::original(&self.pages, source)
            .filter(|card| card.commodity() == Some(id))?
            .row
            .sizes
            .value
            .as_deref()
    }

    fn original(pages: &[OcrPage], source: OcrSource) -> Option<&OcrCard> {
        let page = pages
            .iter()
            .find(|page| page.image.origin().id == source.capture)?;
        page.cards.iter().find(|card| card.index == source.card)
    }
}

impl OcrDraft {
    fn selection(
        &mut self,
        id: CommodityId,
        source: OcrSource,
    ) -> Result<(&mut OcrChoices, &OcrCard), OcrDraftError> {
        let row = self
            .choices
            .get_mut(&id)
            .filter(|row| row.sources.contains(&source))
            .ok_or(OcrDraftError::Invalid)?;
        let card = Self::original(&self.pages, source)
            .filter(|card| card.commodity() == Some(id))
            .ok_or(OcrDraftError::Invalid)?;
        Ok((row, card))
    }

    pub(super) fn choose_sizes(
        &mut self,
        id: CommodityId,
        source: Option<OcrSource>,
    ) -> Result<(), OcrDraftError> {
        if let Some(source) = source {
            let (row, card) = self.selection(id, source)?;
            if row.sizes == Some(source) || card.row.sizes.value.is_none() {
                return Err(OcrDraftError::Invalid);
            }
            row.sizes = Some(source);
        } else {
            self.choices
                .get_mut(&id)
                .and_then(|row| row.sizes.take())
                .ok_or(OcrDraftError::Invalid)?;
        }
        Ok(())
    }

    pub(super) fn choose_price(
        &mut self,
        id: CommodityId,
        source: OcrSource,
    ) -> Result<(), OcrDraftError> {
        let (row, card) = self.selection(id, source)?;
        let field = selected(row.price, source, card.selectable_price())?;
        row.price = Some(field);
        rebind(&mut self.review.major_prices, id, field);
        Ok(())
    }

    pub(super) fn choose_stock(
        &mut self,
        id: CommodityId,
        source: OcrSource,
    ) -> Result<(), OcrDraftError> {
        let (row, card) = self.selection(id, source)?;
        let field = selected(row.stock, source, card.selectable_stock())?;
        row.stock = Some(field);
        rebind(&mut self.review.major_stocks, id, field);
        Ok(())
    }

    pub(super) fn correct_price(
        &mut self,
        id: CommodityId,
        value: Option<PricePerScu>,
    ) -> Result<(), OcrDraftError> {
        if value.is_some_and(PricePerScu::is_zero) {
            return Err(OcrDraftError::Invalid);
        }
        let row = self.choices.get_mut(&id).ok_or(OcrDraftError::Invalid)?;
        row.price = correction(row.price, value)?;
        self.review.major_prices.remove(&id);
        Ok(())
    }

    pub(super) fn correct_stock(
        &mut self,
        id: CommodityId,
        value: Option<ScuQuantity>,
    ) -> Result<(), OcrDraftError> {
        let row = self.choices.get_mut(&id).ok_or(OcrDraftError::Invalid)?;
        row.stock = correction(row.stock, value)?;
        self.review.major_stocks.remove(&id);
        Ok(())
    }
}
