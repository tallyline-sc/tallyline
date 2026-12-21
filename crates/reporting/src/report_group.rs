// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scan evidence retained for grouping before stitching.

use std::collections::{HashMap, HashSet};
use tallyline_recognition::api::model::StitchedScan;

use crate::api::model::{ReportId, ReportKey, ReportState, ScanForGrouping};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::model::CaptureId;

/// Retained scan membership at the time of a grouping decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportMembership<'group> {
    id: ReportId,
    state: ReportState,
    group: &'group ReportGroup,
}

/// Destination for an incoming group, subject to a fresh Draft check at save time.
#[derive(Debug, PartialEq, Eq)]
pub enum GroupDestination {
    /// Start a separate report.
    New,
    /// Exactly one Draft can receive the incoming scans.
    Join(ReportId),
    /// Several Drafts qualify and require a user choice.
    Choose(Vec<ReportId>),
}

/// Refusal to assign inconsistent scan evidence to a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupingError {
    /// A capture would occur more than once.
    DuplicateCapture,
    /// A terminal identity was supplied as zero.
    InvalidTerminal,
    /// Only Drafts can change their source membership.
    NotDraft,
    /// The selection must identify a nonempty proper subset exactly once.
    InvalidSelection,
    /// Both groups must resolve to the same terminal, side and launcher channel.
    IncompatibleKey,
    /// Source reports must have distinct nonzero identities.
    InvalidReportId,
    /// A new batch needs regrouping under the current time window.
    OutsideWindow,
}

/// A nonempty set of source scans for one stitching pass.
#[derive(Debug, PartialEq, Eq)]
pub struct ReportGroup {
    first: ScanForGrouping,
    rest: Vec<ScanForGrouping>,
}

impl ReportGroup {
    pub(crate) fn from_ordered(scans: Vec<ScanForGrouping>) -> Result<Self, GroupingError> {
        let mut scans = scans.into_iter();
        Ok(Self {
            first: scans.next().ok_or(GroupingError::InvalidSelection)?,
            rest: scans.collect(),
        })
    }

    /// Returns the launcher channel shared by every source.
    #[must_use]
    pub const fn environment(&self) -> GameEnvironment {
        self.first.environment()
    }

    /// Returns the oldest recorded instant, retaining uncertainty from any source.
    #[must_use]
    pub fn observed_at(&self) -> CaptureInstant {
        if self.time_is_uncertain() {
            CaptureInstant::Uncertain(self.first.time())
        } else {
            CaptureInstant::Certain(self.first.time())
        }
    }

    pub(crate) fn resolved_key(&self) -> Result<Option<ReportKey>, GroupingError> {
        self.first.key()
    }

    pub(crate) fn matches_sources(&self, key: ReportKey, stitched: &StitchedScan<'_>) -> bool {
        let pages = stitched.coverage().order().pages();
        let scans: HashMap<_, _> = self
            .scans()
            .map(|scan| (scan.capture(), scan.instant()))
            .collect();
        stitched.agreed_side() == Some(key.side())
            && scans.len() == pages.len()
            && pages
                .iter()
                .all(|page| scans.get(&page.capture()) == Some(&page.instant()))
    }

    pub(crate) fn automatic_key(&self) -> Result<Option<ReportKey>, GroupingError> {
        if self.time_is_uncertain() {
            return Ok(None);
        }
        self.resolved_key()
    }

    fn time_is_uncertain(&self) -> bool {
        self.scans()
            .any(|scan| matches!(scan.instant(), CaptureInstant::Uncertain(_)))
    }

    pub(crate) fn identities(&self) -> HashSet<CaptureId> {
        self.scans().map(ScanForGrouping::capture).collect()
    }

    pub(crate) fn overlaps(&self, identities: &HashSet<CaptureId>) -> bool {
        self.scans()
            .any(|scan| identities.contains(&scan.capture()))
    }

    /// Visits every scan once, including its original time evidence.
    pub fn scans(&self) -> impl Iterator<Item = &ScanForGrouping> {
        std::iter::once(&self.first).chain(&self.rest)
    }
}

/// Disjoint sources for two independent stitching passes.
#[derive(Debug)]
pub struct GroupSplit {
    retained: ReportGroup,
    selected: ReportGroup,
}

impl GroupSplit {
    /// Returns the sources remaining on the original Draft.
    #[must_use]
    pub const fn retained(&self) -> &ReportGroup {
        &self.retained
    }

    /// Returns the sources selected for the new Draft.
    #[must_use]
    pub const fn selected(&self) -> &ReportGroup {
        &self.selected
    }
}

impl<'group> ReportMembership<'group> {
    /// Binds the supplied sources to a snapshot of the report lifecycle.
    ///
    /// # Errors
    /// Refuses a zero report identity.
    pub fn new(
        id: ReportId,
        state: ReportState,
        group: &'group ReportGroup,
    ) -> Result<Self, GroupingError> {
        if id.0 == 0 {
            return Err(GroupingError::InvalidReportId);
        }
        Ok(Self { id, state, group })
    }

    /// Returns the local report identity.
    #[must_use]
    pub const fn id(self) -> ReportId {
        self.id
    }

    /// Returns the group's immutable source evidence.
    #[must_use]
    pub const fn group(self) -> &'group ReportGroup {
        self.group
    }

    pub(crate) fn state(self) -> ReportState {
        self.state
    }

    pub(crate) fn require_draft(self) -> Result<(), GroupingError> {
        if self.state != ReportState::Draft {
            return Err(GroupingError::NotDraft);
        }
        Ok(())
    }

    /// Combines the sources of two explicitly selected Drafts without confirming their times.
    ///
    /// # Errors
    /// Refuses closed, repeated or incompatible reports and shared source captures.
    pub fn merge(self, other: Self) -> Result<ReportGroup, GroupingError> {
        self.require_draft()?;
        other.require_draft()?;
        if self.id == other.id {
            return Err(GroupingError::InvalidReportId);
        }
        let key = self
            .group
            .resolved_key()?
            .ok_or(GroupingError::IncompatibleKey)?;
        if other.group.resolved_key()? != Some(key) {
            return Err(GroupingError::IncompatibleKey);
        }
        if other.group.overlaps(&self.group.identities()) {
            return Err(GroupingError::DuplicateCapture);
        }
        let mut scans: Vec<_> = self
            .group
            .scans()
            .chain(other.group.scans())
            .copied()
            .collect();
        scans.sort_unstable_by_key(ScanForGrouping::display_order);
        ReportGroup::from_ordered(scans)
    }

    /// Separates an explicit selection without regrouping either partition.
    ///
    /// # Errors
    /// Refuses a closed report, repeated or unknown sources and empty partitions.
    pub fn split(self, selection: &[CaptureId]) -> Result<GroupSplit, GroupingError> {
        self.require_draft()?;
        if selection.is_empty() || selection.len() > self.group.rest.len() {
            return Err(GroupingError::InvalidSelection);
        }
        let requested: HashSet<_> = selection.iter().copied().collect();
        let (selected, retained): (Vec<_>, Vec<_>) = self
            .group
            .scans()
            .copied()
            .partition(|scan| requested.contains(&scan.capture()));
        if selected.len() != selection.len() {
            return Err(GroupingError::InvalidSelection);
        }
        Ok(GroupSplit {
            retained: ReportGroup::from_ordered(retained)?,
            selected: ReportGroup::from_ordered(selected)?,
        })
    }
}
