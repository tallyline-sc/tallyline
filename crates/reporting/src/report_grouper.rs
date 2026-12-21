// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assigns capture observations to report groups before stitching.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::api::model::{
    GroupDestination, GroupingError, ReportGroup, ReportId, ReportMembership, ReportState,
    ScanForGrouping,
};

/// Maximum elapsed time between successive scans, ten minutes by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupingWindow(Duration);

/// A window outside the positive whole-millisecond range.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidGroupingWindow;

impl Default for GroupingWindow {
    fn default() -> Self {
        Self(Duration::from_mins(10))
    }
}

impl GroupingWindow {
    /// Returns the interval that must survive a local Draft restart.
    #[must_use]
    pub const fn duration(self) -> Duration {
        self.0
    }

    /// Accepts any positive duration representable in whole milliseconds.
    ///
    /// # Errors
    /// Refuses zero or finer precision than the capture clock.
    pub fn new(window: Duration) -> Result<Self, InvalidGroupingWindow> {
        if window.is_zero() || !window.subsec_nanos().is_multiple_of(1_000_000) {
            return Err(InvalidGroupingWindow);
        }
        Ok(Self(window))
    }
}

/// Groups supplied scans with the selected rolling window.
#[derive(Default)]
pub struct ReportGrouper {
    window: GroupingWindow,
}

impl ReportGrouper {
    /// Uses the selected window for group formation and Draft matching.
    #[must_use]
    pub const fn new(window: GroupingWindow) -> Self {
        Self { window }
    }

    /// Checks two consecutive scans without building a batch or retaining source data.
    #[must_use]
    pub fn can_pair(&self, left: &ScanForGrouping, right: &ScanForGrouping) -> bool {
        left.capture() != right.capture()
            && matches!((left.automatic_key(), right.automatic_key()), (Ok(Some(a)), Ok(Some(b))) if a == b)
            && self.within_window(left, right)
    }

    /// Groups incoming scans using consecutive recording times.
    ///
    /// # Errors
    /// Refuses repeated sources before returning any groups.
    pub fn group(
        &self,
        mut scans: Vec<ScanForGrouping>,
    ) -> Result<Vec<ReportGroup>, GroupingError> {
        scans.sort_unstable_by_key(ScanForGrouping::display_order);
        let mut groups = Vec::<Vec<ScanForGrouping>>::new();
        let mut latest = HashMap::<_, usize>::new();
        let mut seen = HashSet::new();
        for scan in scans {
            if !seen.insert(scan.capture()) {
                return Err(GroupingError::DuplicateCapture);
            }
            if let Some(key) = scan.automatic_key()? {
                if let Some(index) = latest.get(&key)
                    && let Some(group) = groups.get_mut(*index)
                    && let Some(previous) = group.last()
                    && self.within_window(previous, &scan)
                {
                    group.push(scan);
                    continue;
                }
                latest.insert(key, groups.len());
            }
            groups.push(vec![scan]);
        }
        groups.into_iter().map(ReportGroup::from_ordered).collect()
    }

    /// Finds Drafts for new captures without combining existing reports.
    ///
    /// # Errors
    /// Refuses stale grouping, inconsistent report IDs and sources in retained reports.
    pub fn destination(
        &self,
        incoming: &ReportGroup,
        reports: &[ReportMembership<'_>],
    ) -> Result<GroupDestination, GroupingError> {
        let candidates = self.candidates(incoming, None, reports)?;
        Ok(match candidates.as_slice() {
            [] => GroupDestination::New,
            [only] => GroupDestination::Join(*only),
            _ => GroupDestination::Choose(candidates),
        })
    }

    /// Lists merge offers after a Draft key or time change, excluding the source.
    ///
    /// # Errors
    /// Refuses a closed source or inconsistent report identities.
    pub fn merge_candidates(
        &self,
        source: ReportMembership<'_>,
        reports: &[ReportMembership<'_>],
    ) -> Result<Vec<ReportId>, GroupingError> {
        source.require_draft()?;
        self.candidates(source.group(), Some(source), reports)
    }

    fn candidates(
        &self,
        incoming: &ReportGroup,
        source: Option<ReportMembership<'_>>,
        reports: &[ReportMembership<'_>],
    ) -> Result<Vec<ReportId>, GroupingError> {
        let incoming_ids = incoming.identities();
        let incoming_key = incoming.automatic_key()?;
        if source.is_none()
            && incoming_key.is_some()
            && incoming
                .scans()
                .zip(incoming.scans().skip(1))
                .any(|(previous, next)| !self.within_window(previous, next))
        {
            return Err(GroupingError::OutsideWindow);
        }
        let mut identities = HashSet::new();
        let mut candidates = Vec::new();
        for report in reports {
            if !identities.insert(report.id()) {
                return Err(GroupingError::InvalidReportId);
            }
            if source.is_some_and(|item| item.id() == report.id()) {
                if source != Some(*report) {
                    return Err(GroupingError::InvalidReportId);
                }
                continue;
            }
            if report.state() == ReportState::Discarded {
                continue;
            }
            if report.group().overlaps(&incoming_ids) {
                if source.is_some() {
                    continue;
                }
                return Err(GroupingError::DuplicateCapture);
            }
            if report.state() == ReportState::Draft
                && incoming_key.is_some()
                && report.group().automatic_key()? == incoming_key
                && self.nearby(incoming, report.group())
            {
                candidates.push(report.id());
            }
        }
        candidates.sort_unstable();
        Ok(candidates)
    }

    fn within_window(&self, left: &ScanForGrouping, right: &ScanForGrouping) -> bool {
        left.time().millis().abs_diff(right.time().millis()) <= self.window.0.as_millis()
    }

    fn nearby(&self, left: &ReportGroup, right: &ReportGroup) -> bool {
        let mut a = left.scans().peekable();
        let mut b = right.scans().peekable();
        while let (Some(x), Some(y)) = (a.peek(), b.peek()) {
            if self.within_window(x, y) {
                return true;
            }
            if x.time() < y.time() {
                a.next();
            } else {
                b.next();
            }
        }
        false
    }
}
