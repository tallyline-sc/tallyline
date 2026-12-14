// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Side-specific catalogue hints for a resolved report group.

use crate::commodity_name::NameDecision;
use crate::commodity_rows::StitchedScan;
use std::collections::BTreeSet;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::CommodityId;

/// Comparison against the chosen terminal's published assortment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogueComparison {
    /// The group lacks a matching reference.
    NoReference,
    /// At least one capture contradicts the selected side.
    SideConflict,
    /// The retrieved assortment contains no prices on the captured side.
    EmptySide {
        /// Complete, resolved rows for review against the empty list.
        unlisted: Vec<CommodityId>,
    },
    /// The price list exceeds the supported comparison budget.
    LimitExceeded,
    /// Independent review hints in commodity identity order.
    Compared {
        /// Listed identities with no possible observation.
        unobserved: Vec<CommodityId>,
        /// Complete, resolved rows outside the listed assortment.
        unlisted: Vec<CommodityId>,
    },
}

pub(crate) fn compare(
    snapshot: &ReferenceSnapshot,
    listing: impl Iterator<Item = CommodityId>,
    group: &StitchedScan<'_>,
) -> CatalogueComparison {
    let listed: BTreeSet<_> = listing.collect();
    if !snapshot.covers_commodities(listed.union(group.candidates()).copied()) {
        return CatalogueComparison::NoReference;
    }
    let mut unlisted = Vec::new();
    for row in group.rows() {
        if let NameDecision::Unique(id) = row.name()
            && !listed.contains(id)
        {
            unlisted.push(*id);
        }
    }
    unlisted.sort_unstable();
    if listed.is_empty() {
        return CatalogueComparison::EmptySide { unlisted };
    }
    let unobserved = listed
        .into_iter()
        .filter(|&id| !group.may_contain(id))
        .collect();
    CatalogueComparison::Compared {
        unobserved,
        unlisted,
    }
}
