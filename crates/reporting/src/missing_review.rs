// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Missing decisions for the supplied evidence of a single scan group.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::api::model::{ReportGroup, ReportId, ReportKey, ReportMembership};
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{CatalogueComparison, StitchedScan};
use tallyline_shared_kernel::api::model::{CommodityId, UexEnvironment};

/// A missing decision cannot be supported by this evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingRefusal {
    /// Only an editable Draft accepts missing decisions.
    NotDraft,
    /// The scans lack a resolved key.
    Unresolved,
    /// A page, section or interval remains uncertain.
    Incomplete,
    /// The pages belong to different sources or a different trade side.
    WrongGroup,
    /// A mark belongs to another report.
    WrongReport,
    /// The terminal, side, channel or mapped reference environment changed.
    IdentityChanged,
    /// The commodity is already marked.
    AlreadyMarked,
    /// No decision exists for this commodity.
    NotMarked,
    /// A complete, partial or unresolved reading could account for the good.
    PossibleObservation,
    /// The catalogue does not establish an absence.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    key: ReportKey,
    environment: UexEnvironment,
}

/// Assesses the supplied evidence for one scan-based Draft.
pub struct MissingReview;

impl MissingReview {
    /// Offers only goods that have no possible observation on the captured side.
    ///
    /// # Errors
    /// Requires an editable Draft, matching sources, full coverage and a current reference.
    pub fn assess(
        draft: ReportMembership<'_>,
        stitched: &StitchedScan<'_>,
        mapping: &EnvironmentMapping,
        resolver: &TerminalResolver<'_>,
    ) -> Result<MissingDecisions, MissingRefusal> {
        draft
            .require_draft()
            .map_err(|_| MissingRefusal::NotDraft)?;
        let key = draft
            .group()
            .resolved_key()
            .map_err(|_| MissingRefusal::Unresolved)?
            .ok_or(MissingRefusal::Unresolved)?;
        let environment = mapping.environment(key.environment());
        check_sources(draft.group(), key, stitched)?;
        let CatalogueComparison::Compared { unobserved, .. } =
            resolver.compare_catalogue(environment, key.terminal(), stitched)
        else {
            return Err(MissingRefusal::Unavailable);
        };
        Ok(MissingDecisions {
            report: draft.id(),
            identity: Some(Identity { key, environment }),
            eligible: unobserved.into(),
            marked: BTreeSet::new(),
        })
    }
}

fn check_sources(
    group: &ReportGroup,
    key: ReportKey,
    stitched: &StitchedScan<'_>,
) -> Result<(), MissingRefusal> {
    if !stitched.coverage().full_coverage() {
        return Err(MissingRefusal::Incomplete);
    }
    if stitched.has_clipped_name() {
        return Err(MissingRefusal::PossibleObservation);
    }
    let pages = stitched.coverage().order().pages();
    let scans: HashMap<_, _> = group
        .scans()
        .map(|scan| (scan.capture(), scan.instant()))
        .collect();
    if stitched.agreed_side() != Some(key.side())
        || scans.len() != pages.len()
        || pages
            .iter()
            .any(|page| scans.get(&page.capture()) != Some(&page.instant()))
    {
        return Err(MissingRefusal::WrongGroup);
    }
    Ok(())
}

/// Replacement assessment and reasons for each withdrawn choice.
#[derive(Debug)]
pub struct MissingRecheck {
    /// Decisions against the new evidence.
    pub decisions: MissingDecisions,
    /// Revoked goods in commodity identity order.
    pub revoked: Vec<(CommodityId, MissingRefusal)>,
}

/// Explicit choices and the evidence limiting them, without observed fields or screen positions.
#[derive(Debug)]
pub struct MissingDecisions {
    report: ReportId,
    identity: Option<Identity>,
    eligible: Arc<[CommodityId]>,
    marked: BTreeSet<CommodityId>,
}

impl MissingDecisions {
    /// Returns unobserved goods in commodity identity order.
    #[must_use]
    pub fn eligible(&self) -> &[CommodityId] {
        &self.eligible
    }

    /// Visits the selected goods in commodity identity order.
    pub fn marked(&self) -> impl Iterator<Item = CommodityId> + '_ {
        self.marked.iter().copied()
    }

    /// Marks one eligible commodity on user request.
    ///
    /// # Errors
    /// Refuses duplicate choices and goods outside this assessment.
    pub fn mark_missing(&self, good: CommodityId) -> Result<Self, MissingRefusal> {
        if self.eligible.binary_search(&good).is_err() {
            return Err(MissingRefusal::Unavailable);
        }
        if self.marked.contains(&good) {
            return Err(MissingRefusal::AlreadyMarked);
        }
        let mut marked = self.marked.clone();
        marked.insert(good);
        Ok(self.with_choices(marked))
    }

    /// Withdraws an explicit choice without requiring a current listing.
    ///
    /// # Errors
    /// Requires an existing mark on the requested commodity.
    pub fn unmark_missing(&self, good: CommodityId) -> Result<Self, MissingRefusal> {
        if !self.marked.contains(&good) {
            return Err(MissingRefusal::NotMarked);
        }
        let mut marked = self.marked.clone();
        marked.remove(&good);
        Ok(self.with_choices(marked))
    }

    fn with_choices(&self, marked: BTreeSet<CommodityId>) -> Self {
        Self {
            report: self.report,
            identity: self.identity,
            eligible: Arc::clone(&self.eligible),
            marked,
        }
    }

    /// Replaces the assessment and revokes choices no longer supported.
    ///
    /// # Errors
    /// Requires the original Draft.
    pub fn recheck(
        &self,
        draft: ReportMembership<'_>,
        stitched: &StitchedScan<'_>,
        mapping: &EnvironmentMapping,
        resolver: &TerminalResolver<'_>,
    ) -> Result<MissingRecheck, MissingRefusal> {
        if self.report != draft.id() {
            return Err(MissingRefusal::WrongReport);
        }
        let mut decisions = match MissingReview::assess(draft, stitched, mapping, resolver) {
            Ok(current) => current,
            Err(MissingRefusal::NotDraft) => return Err(MissingRefusal::NotDraft),
            Err(reason) => return Ok(self.revoke_all(reason)),
        };
        let mut revoked = Vec::new();
        for good in self.marked() {
            if self.identity != decisions.identity {
                revoked.push((good, MissingRefusal::IdentityChanged));
            } else if stitched.may_contain(good) {
                revoked.push((good, MissingRefusal::PossibleObservation));
            } else if decisions.eligible.binary_search(&good).is_err() {
                revoked.push((good, MissingRefusal::Unavailable));
            } else {
                decisions.marked.insert(good);
            }
        }
        Ok(MissingRecheck { decisions, revoked })
    }

    fn revoke_all(&self, reason: MissingRefusal) -> MissingRecheck {
        MissingRecheck {
            decisions: Self {
                report: self.report,
                identity: None,
                eligible: Arc::default(),
                marked: BTreeSet::new(),
            },
            revoked: self.marked().map(|good| (good, reason)).collect(),
        }
    }
}
