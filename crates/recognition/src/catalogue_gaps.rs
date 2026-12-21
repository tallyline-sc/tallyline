// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Side-specific catalogue hints for a resolved report group.

use crate::assortment::Coverage;
use crate::commodity_name::NameDecision;
use crate::commodity_rows::StitchedScan;
use crate::confidence::Confidence;
use std::collections::{BTreeMap, BTreeSet};
use tallyline_reference_data::api::model::TerminalPriors;
use tallyline_shared_kernel::api::model::{CommodityId, TradeSide};

/// Reason a resolved row requires review outside the captured side's assortment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlistedCommodity {
    /// The terminal supplied no price row for this commodity.
    UnexpectedCommodity(CommodityId),
    /// The terminal published a positive price only on the opposite side.
    InconsistentSide(CommodityId),
    /// The opposite price row is outdated or dated in the future.
    UnverifiedSide(CommodityId),
}

impl UnlistedCommodity {
    /// Returns the original global identity for the row under review.
    #[must_use]
    pub const fn commodity(self) -> CommodityId {
        match self {
            Self::UnexpectedCommodity(id)
            | Self::InconsistentSide(id)
            | Self::UnverifiedSide(id) => id,
        }
    }

    /// Requires confirmation of the name while preserving stricter confidence limits.
    #[must_use]
    pub fn cap(self, confidence: Confidence) -> Confidence {
        confidence.lower(Confidence::CONFIRM)
    }
}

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
        unlisted: Vec<UnlistedCommodity>,
    },
    /// The price list exceeds the supported comparison budget.
    LimitExceeded,
    /// Independent review hints in commodity identity order.
    Compared {
        /// Listed identities with no possible observation.
        unobserved: Vec<CommodityId>,
        /// Complete, resolved rows outside the listed assortment.
        unlisted: Vec<UnlistedCommodity>,
    },
}

fn unlisted_goods(
    coverage: &Coverage<'_>,
    priors: &TerminalPriors,
    listed: &BTreeSet<CommodityId>,
    group: &StitchedScan<'_>,
) -> Vec<UnlistedCommodity> {
    let mut missing = BTreeMap::new();
    for row in group.rows() {
        if let NameDecision::Unique(id) = row.name()
            && !listed.contains(id)
        {
            missing.insert(*id, UnlistedCommodity::UnexpectedCommodity(*id));
        }
    }
    for prior in priors.rows() {
        let id = prior.commodity();
        if let Some(reason) = missing.get_mut(&id) {
            *reason = if coverage.current(prior.provenance().modified_at) {
                UnlistedCommodity::InconsistentSide(id)
            } else {
                UnlistedCommodity::UnverifiedSide(id)
            };
        }
    }
    missing.into_values().collect()
}

pub(crate) fn compare(
    coverage: &Coverage<'_>,
    priors: &TerminalPriors,
    side: TradeSide,
    group: &StitchedScan<'_>,
) -> CatalogueComparison {
    let Some(listing) = coverage.current_listing(priors, side) else {
        return CatalogueComparison::NoReference;
    };
    let listed: BTreeSet<_> = listing.collect();
    if !coverage
        .snapshot
        .covers_commodities(listed.union(group.candidates()).copied())
    {
        return CatalogueComparison::NoReference;
    }
    let unlisted = unlisted_goods(coverage, priors, &listed, group);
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
