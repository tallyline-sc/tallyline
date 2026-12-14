// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Confirmed row removals and whole-Report withdrawal.

use super::{InvalidReport, Report, ReportChange, ReportEventKind, ReportState};
use tallyline_shared_kernel::api::model::{RowId, SubmissionJobId, SubmissionMode};

impl Report {
    /// Borrows confirmed removals in original Report order.
    #[must_use]
    pub fn withdrawn_rows(&self) -> &[RowId] {
        &self.lifecycle.withdrawn_rows
    }

    /// Records a confirmed removal for the owning job.
    ///
    /// # Errors
    /// Refuses a test release, another job, an unsubmitted row or an inconsistent accepted set.
    pub fn apply_withdrawal(
        &self,
        job: SubmissionJobId,
        row: RowId,
        resolved_accepted: Option<&[RowId]>,
    ) -> Result<ReportChange, InvalidReport> {
        self.change_withdrawals(job, Some(row), resolved_accepted)
    }

    /// Reassesses recorded removals against a complete, updated set of accepted rows.
    ///
    /// # Errors
    /// Refuses another job, missing removals or an inconsistent accepted set.
    pub fn reconcile_withdrawals(
        &self,
        job: SubmissionJobId,
        accepted: &[RowId],
    ) -> Result<ReportChange, InvalidReport> {
        self.change_withdrawals(job, None, Some(accepted))
    }

    fn change_withdrawals(
        &self,
        job: SubmissionJobId,
        confirmed: Option<RowId>,
        resolved_accepted: Option<&[RowId]>,
    ) -> Result<ReportChange, InvalidReport> {
        if !self.release_binding().is_some_and(|binding| {
            binding.job() == Some(job) && binding.mode() == SubmissionMode::Production
        }) || !matches!(
            self.state(),
            ReportState::Submitted | ReportState::PartiallyAccepted | ReportState::Withdrawn
        ) {
            return Err(InvalidReport);
        }
        let removed: Vec<_> = self
            .entered_row_ids()
            .filter(|id| Some(*id) == confirmed || self.withdrawn_rows().contains(id))
            .collect();
        if removed.is_empty() || confirmed.is_some_and(|id| !removed.contains(&id)) {
            return Err(InvalidReport);
        }
        let mut state = self.state();
        if let Some(accepted) = resolved_accepted {
            if !self.ordered_rows(accepted) || removed.iter().any(|id| !accepted.contains(id)) {
                return Err(InvalidReport);
            }
            let complete = accepted.len() == self.entered_row_ids().count();
            if self.state() == ReportState::Submitted && !complete {
                return Err(InvalidReport);
            }
            state = if removed.len() == accepted.len() {
                ReportState::Withdrawn
            } else if complete {
                ReportState::Submitted
            } else {
                ReportState::PartiallyAccepted
            };
        }
        if removed == self.withdrawn_rows() && state == self.state() {
            return ReportChange::new(self.version(), self.clone(), None);
        }
        let mut next = self.advanced()?;
        next.lifecycle.withdrawn_rows = removed;
        next.lifecycle.state = state;
        let event = if state == self.state() {
            None
        } else if state == ReportState::Withdrawn {
            Some(ReportEventKind::Withdrawn)
        } else {
            (state == ReportState::Submitted).then_some(ReportEventKind::Submitted)
        };
        ReportChange::new(self.version(), next, event)
    }

    pub(super) fn ordered_rows(&self, subset: &[RowId]) -> bool {
        let mut rows = self.entered_row_ids();
        subset.iter().all(|id| rows.any(|row| row == *id))
    }
}
