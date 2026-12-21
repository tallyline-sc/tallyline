// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Name comparison across the mapped commodity catalogue.

use crate::api::model::ReferenceSnapshot;
use crate::name_comparison::{Comparison, MAX_SPELLINGS, Matches, NameSettings};
use crate::name_tokens::NameLimit;
use std::collections::BTreeSet;
use tallyline_shared_kernel::api::model::CommodityId;

/// Global results including alternatives for unreliable name readings.
#[derive(Default)]
pub struct NameMatches(Matches<CommodityId>);

impl NameMatches {
    /// Returns whether the best spelling or a distinguishing alternative contains a number.
    #[must_use]
    pub const fn has_numbered_spelling(&self) -> bool {
        self.0.numbered
    }

    /// Returns whether number-bearing words differ from the highest-scoring spelling.
    #[must_use]
    pub const fn has_number_conflict(&self) -> bool {
        self.0.number_conflict
    }

    /// Returns close scores and unresolved distinctions, sorted by identity.
    #[must_use]
    pub fn contenders(self) -> Vec<CommodityId> {
        self.0.contenders.into_iter().collect()
    }

    /// Includes near-duplicates when the reader cannot certify a distinguishing token.
    #[must_use]
    pub fn alternatives(mut self) -> Vec<CommodityId> {
        self.0.contenders.append(&mut self.0.neighbours);
        self.contenders()
    }
}

impl ReferenceSnapshot {
    /// Checks the required identities against the mapped commodity vocabulary.
    #[must_use]
    pub fn covers_commodities(&self, ids: impl Iterator<Item = CommodityId>) -> bool {
        let mut remaining: BTreeSet<_> = ids.collect();
        for item in self.commodity_entries() {
            if remaining.is_empty() {
                break;
            }
            remaining.remove(&item.id());
        }
        remaining.is_empty()
    }

    /// Compares the full mapped vocabulary with the supplied card spelling.
    ///
    /// # Errors
    /// Returns a limit failure before any partial results can be used.
    pub fn commodity_name_matches(
        &self,
        text: &str,
        localised: &[(CommodityId, &str)],
        settings: NameSettings,
    ) -> Result<NameMatches, NameLimit> {
        let mut comparison = Comparison::new(text)?;
        let capacity = MAX_SPELLINGS
            .checked_sub(localised.len())
            .ok_or(NameLimit)?;
        let mut available = BTreeSet::new();
        for (index, item) in self.commodity_entries().enumerate() {
            if index >= capacity {
                return Err(NameLimit);
            }
            if !localised.is_empty() {
                available.insert(item.id());
            }
            comparison.add(item.id(), item.name())?;
        }
        for &(id, name) in localised {
            if available.contains(&id) {
                comparison.add(id, name)?;
            }
        }
        comparison.finish(settings).map(NameMatches)
    }
}
