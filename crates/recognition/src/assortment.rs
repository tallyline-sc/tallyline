// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent, side-specific coverage of globally recognised goods.

use crate::shop_sections::SideDecision;
use crate::terminal_settings::{FULL_PERCENT, TerminalResolutionSettings};
use std::collections::BTreeSet;
use std::time::Duration;
use tallyline_reference_data::api::model::{
    Endpoint, PricePrior, ReferenceSnapshot, TerminalPriors,
};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};

pub(crate) const MAX_PRICE_ROWS: usize = 65_536;

/// A matching terminal within the mapped environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalCandidate {
    terminal: TerminalId,
    assessment: Assortment,
}

impl TerminalCandidate {
    /// Returns the selectable terminal identity.
    #[must_use]
    pub const fn terminal(&self) -> TerminalId {
        self.terminal
    }

    /// Returns the evidence from the captured side.
    #[must_use]
    pub const fn assessment(&self) -> &Assortment {
        &self.assessment
    }
}

/// Captured-side coverage of distinct, globally resolved goods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assortment {
    /// A comparison would be unreliable.
    NoReference,
    /// The terminal lists every resolved good.
    ContainsAll,
    /// Unlisted identities requiring an explicit choice.
    LocationAssortmentMismatch(Vec<CommodityId>),
}

pub(crate) struct Coverage<'reference> {
    pub(crate) snapshot: &'reference ReferenceSnapshot,
    pub(crate) settings: TerminalResolutionSettings,
    now: Timestamp,
    limit: Duration,
}

impl<'reference> Coverage<'reference> {
    pub(crate) fn new(
        snapshot: &'reference ReferenceSnapshot,
        now: Timestamp,
        settings: TerminalResolutionSettings,
    ) -> Self {
        const SECONDS_PER_DAY: u64 = 86_400;
        let days = snapshot.effective_staleness(settings.staleness).days();
        let limit = Duration::from_secs(u64::from(days) * SECONDS_PER_DAY);
        Self {
            snapshot,
            settings,
            now,
            limit,
        }
    }

    pub(crate) fn winner(
        &self,
        candidates: &[TerminalCandidate],
        count: usize,
    ) -> Option<TerminalId> {
        let mut winner = None;
        for candidate in candidates {
            winner = match &candidate.assessment {
                Assortment::ContainsAll if winner.is_none() => Some(candidate.terminal),
                Assortment::LocationAssortmentMismatch(missing)
                    if missing.len() * FULL_PERCENT >= count * self.settings.margin_percent =>
                {
                    winner
                }
                Assortment::NoReference
                | Assortment::ContainsAll
                | Assortment::LocationAssortmentMismatch(_) => return None,
            };
        }
        winner
    }

    pub(crate) fn current(&self, time: Timestamp) -> bool {
        self.now
            .millis()
            .checked_sub(time.millis())
            .is_some_and(|age| age <= self.limit.as_millis())
    }

    pub(crate) fn current_listing<'rows>(
        &self,
        priors: &'rows TerminalPriors,
        side: TradeSide,
    ) -> Option<impl Iterator<Item = CommodityId> + 'rows> {
        let fetched = self
            .snapshot
            .fetched_at(Endpoint::TerminalPriors(priors.terminal()))?;
        let traded = priors.rows().iter().filter(move |row| row.side() == side);
        if !self.current(fetched)
            || !traded
                .clone()
                .all(|row| self.current(row.provenance().modified_at))
        {
            return None;
        }
        Some(traded.map(PricePrior::commodity))
    }

    pub(crate) fn candidates(
        &self,
        ids: &[TerminalId],
        side: SideDecision,
        goods: &BTreeSet<CommodityId>,
    ) -> Option<Vec<TerminalCandidate>> {
        let mut remaining = MAX_PRICE_ROWS;
        let mut candidates = Vec::with_capacity(ids.len());
        for &terminal in ids {
            let assessment = if let Some(priors) = self.snapshot.terminal_priors(terminal) {
                remaining = remaining.checked_sub(priors.rows().len())?;
                self.assess(priors, side, goods)
            } else {
                Assortment::NoReference
            };
            candidates.push(TerminalCandidate {
                terminal,
                assessment,
            });
        }
        Some(candidates)
    }

    fn assess(
        &self,
        priors: &TerminalPriors,
        side: SideDecision,
        goods: &BTreeSet<CommodityId>,
    ) -> Assortment {
        let SideDecision::Resolved(side) = side else {
            return Assortment::NoReference;
        };
        if goods.len() < self.settings.minimum {
            return Assortment::NoReference;
        }
        let Some(listing) = self.current_listing(priors, side) else {
            return Assortment::NoReference;
        };
        let mut missing = goods.clone();
        let mut listed = false;
        for commodity in listing {
            listed = true;
            missing.remove(&commodity);
        }
        if !listed {
            Assortment::NoReference
        } else if missing.is_empty() {
            Assortment::ContainsAll
        } else {
            Assortment::LocationAssortmentMismatch(missing.into_iter().collect())
        }
    }
}
