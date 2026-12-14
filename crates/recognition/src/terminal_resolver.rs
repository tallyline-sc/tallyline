// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Location evidence for supported shop readings.

use crate::assortment::{Assortment, Coverage, MAX_PRICE_ROWS, TerminalCandidate};
use crate::catalogue_gaps::{self, CatalogueComparison};
use crate::commodity_name::NameDecision;
use crate::commodity_rows::StitchedScan;
use crate::shop_sections::ShopReading;
use crate::terminal_settings::TerminalResolutionSettings;
use std::collections::BTreeSet;
use tallyline_reference_data::api::model::{
    LocationEvidence, ReferenceSnapshot, TerminalNames, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp};

/// Terminal selection from location and side-specific catalogue evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalDecision {
    /// No selectable label matches the supplied location.
    Unknown,
    /// A refinery screen stays outside the commodity report flow.
    UnsupportedRefinery,
    /// Only this terminal clears the containment and separation requirements.
    Resolved(TerminalId),
    /// A complete comparison exceeded the supported work budget.
    LimitExceeded,
    /// A sole proposal with no reliable comparison requires confirmation at 0.75.
    NoReference(TerminalId),
    /// Selection is mandatory and no candidate is preselected.
    Ambiguous(Vec<TerminalCandidate>),
}

/// Evaluates inventory labels independently of previous captures.
pub struct TerminalResolver<'reference> {
    coverage: Coverage<'reference>,
    refinery_labels: &'reference [&'reference str],
}

impl<'reference> TerminalResolver<'reference> {
    /// Uses an immutable snapshot for this capture.
    #[must_use]
    pub fn new(
        snapshot: &'reference ReferenceSnapshot,
        now: Timestamp,
        settings: TerminalResolutionSettings,
    ) -> Self {
        Self {
            coverage: Coverage::new(snapshot, now, settings),
            refinery_labels: &[],
        }
    }

    /// Adds recognition-only refinery labels from the same mapped environment.
    #[must_use]
    pub fn with_refinery_labels(
        mut self,
        environment: UexEnvironment,
        labels: &'reference [&'reference str],
    ) -> Self {
        self.refinery_labels = if self.coverage.snapshot.environment() == environment {
            labels
        } else {
            &[]
        };
        self
    }

    /// Compares the shop's supported cards to the assortment of each candidate.
    /// Supply one global decision per original card, including placeholders for partial cards.
    #[must_use]
    pub fn resolve(
        &self,
        location: LocationEvidence<'_>,
        shop: &ShopReading,
        names: &[NameDecision],
    ) -> TerminalDecision {
        let Ok(labels) = self.coverage.snapshot.terminal_name_matches(
            location,
            self.coverage.settings.names,
            self.refinery_labels,
        ) else {
            return TerminalDecision::LimitExceeded;
        };
        let ids = match &labels {
            TerminalNames::Unknown => return TerminalDecision::Unknown,
            TerminalNames::Refinery => return TerminalDecision::UnsupportedRefinery,
            TerminalNames::Location(ids) | TerminalNames::Ambiguous(ids) => ids,
        };
        let goods = self.goods(shop, names);
        let Some(candidates) = self.coverage.candidates(ids, shop.side(), &goods) else {
            return TerminalDecision::LimitExceeded;
        };
        match candidates.as_slice() {
            _ if matches!(labels, TerminalNames::Ambiguous(_)) => {
                TerminalDecision::Ambiguous(candidates)
            }
            [only] if only.assessment() == &Assortment::NoReference => {
                TerminalDecision::NoReference(only.terminal())
            }
            _ => match self.coverage.winner(&candidates, goods.len()) {
                Some(terminal) => TerminalDecision::Resolved(terminal),
                None => TerminalDecision::Ambiguous(candidates),
            },
        }
    }

    /// Compares the chosen terminal with a stitched group without changing its rows.
    #[must_use]
    pub fn compare_catalogue(
        &self,
        environment: UexEnvironment,
        terminal: TerminalId,
        group: &StitchedScan<'_>,
    ) -> CatalogueComparison {
        let Some(side) = group.agreed_side() else {
            return CatalogueComparison::SideConflict;
        };
        let snapshot = self.coverage.snapshot;
        if snapshot.environment() != environment || snapshot.terminal(terminal).is_none() {
            return CatalogueComparison::NoReference;
        }
        let Some(priors) = snapshot.terminal_priors(terminal) else {
            return CatalogueComparison::NoReference;
        };
        if priors.rows().len() > MAX_PRICE_ROWS {
            return CatalogueComparison::LimitExceeded;
        }
        let Some(listing) = self.coverage.current_listing(priors, side) else {
            return CatalogueComparison::NoReference;
        };
        catalogue_gaps::compare(snapshot, listing, group)
    }

    fn goods(&self, shop: &ShopReading, names: &[NameDecision]) -> BTreeSet<CommodityId> {
        if names.len() != shop.cards.len() {
            return BTreeSet::new();
        }
        let mut goods = BTreeSet::new();
        for index in shop.supported_indices() {
            if let Some(NameDecision::Unique(id)) = names.get(index) {
                if self.coverage.snapshot.commodity(*id).is_none() {
                    return BTreeSet::new();
                }
                goods.insert(*id);
            }
        }
        goods
    }
}
