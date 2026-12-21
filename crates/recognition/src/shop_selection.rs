// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked name decisions for the visible cards of a corrected shop.

use crate::commodity_name::NameDecision;
use crate::commodity_rows::Scan;
use crate::shop_preview::ShopPreview;
use std::collections::{BTreeMap, BTreeSet};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId};

/// A session choice about one complete card, independent of price or quantity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShopChoice {
    /// Keep the global name decision unchanged.
    #[default]
    Pending,
    /// Use one of the proposed identities for this comparison.
    Selected(CommodityId),
    /// Leave this card out while retaining its evidence against absence.
    Excluded,
}

/// A comparison retaining the original layout and every selected card's position.
pub struct ShopSelection<'a> {
    preview: &'a ShopPreview,
    selected: BTreeMap<usize, NameDecision>,
    included: BTreeSet<usize>,
}

impl ShopPreview {
    /// Applies decisions in candidate order and rejects choices outside the original proposals.
    #[must_use]
    pub fn select_names(&self, choices: &[ShopChoice]) -> Option<ShopSelection<'_>> {
        if choices.len() != self.indices().len() || self.reading().is_none() {
            return None;
        }
        let mut selected = BTreeMap::new();
        let mut included = BTreeSet::new();
        for (&index, &choice) in self.indices().iter().zip(choices) {
            let name = self.original_names().get(index)?;
            match (choice, name) {
                (ShopChoice::Pending, _) => (),
                (ShopChoice::Selected(id), NameDecision::Ambiguous(ids)) if ids.contains(&id) => {
                    selected.insert(index, NameDecision::Unique(id));
                }
                (ShopChoice::Excluded, name) if name.unique().is_none() => continue,
                (ShopChoice::Selected(_) | ShopChoice::Excluded, _) => return None,
            }
            included.insert(index);
        }
        Some(ShopSelection {
            preview: self,
            selected,
            included,
        })
    }
}

impl ShopSelection<'_> {
    /// Binds eligible fields to the original source while keeping all names for gap checks.
    #[must_use]
    pub fn scan(&self, capture: CaptureId, time: CaptureInstant) -> Option<Scan<'_>> {
        Some(
            self.preview
                .scan(capture, time)?
                .with_selection(&self.included, &self.selected),
        )
    }
}
