// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit immutable-origin copying into separate unreviewed Drafts.

use super::{InvalidReport, Report, ReportId, ReportRow};
use crate::api::AttachmentEdit;
use crate::api::model::ReportState;
use tallyline_shared_kernel::api::model::{RowId, SubmissionMode};

impl Report {
    /// Copies an eligible immutable origin into a separate unreviewed Draft.
    /// A withdrawn origin needs confirmed removal of every original production row.
    ///
    /// # Errors
    /// Refuses another source phase or a reused or missing identity.
    pub fn duplicate_as_draft(&self, id: ReportId) -> Result<Self, InvalidReport> {
        let eligible = match self.state() {
            ReportState::OutcomeUnknown | ReportState::Rejected => true,
            ReportState::Withdrawn => {
                self.release_binding()
                    .is_some_and(|binding| binding.mode() == SubmissionMode::Production)
                    && self
                        .entered_row_ids()
                        .eq(self.withdrawn_rows().iter().copied())
            }
            ReportState::Draft
            | ReportState::Released
            | ReportState::Queued
            | ReportState::WaitingForCooldown(_)
            | ReportState::Submitted
            | ReportState::PartiallyAccepted
            | ReportState::Discarded => false,
        };
        if !eligible {
            return Err(InvalidReport);
        }
        self.copied_draft(id, self.rows())
    }

    /// Copies the workflow-selected resolved not-accepted subset into a separate unreviewed Draft.
    ///
    /// # Errors
    /// Requires a partial or withdrawn origin, a fresh identity and a nonempty selection
    /// of entered, unremoved rows in original order.
    pub fn duplicate_partial_rows_as_draft(
        &self,
        id: ReportId,
        rows: &[RowId],
    ) -> Result<Self, InvalidReport> {
        if rows.is_empty()
            || !matches!(
                self.state(),
                ReportState::PartiallyAccepted | ReportState::Withdrawn
            )
        {
            return Err(InvalidReport);
        }
        let mut selected = rows.iter().copied().peekable();
        let mut removed = self.withdrawn_rows().iter().copied().peekable();
        let eligible = self.rows().iter().filter(|row| {
            removed.next_if_eq(&row.id()).is_none()
                && row.entered()
                && selected.next_if_eq(&row.id()).is_some()
        });
        let draft = self.copied_draft(id, eligible)?;
        if selected.next().is_some() {
            return Err(InvalidReport);
        }
        Ok(draft)
    }
    fn copied_draft<'a>(
        &self,
        id: ReportId,
        rows: impl IntoIterator<Item = &'a ReportRow>,
    ) -> Result<Self, InvalidReport> {
        if id == self.id() {
            return Err(InvalidReport);
        }
        let mut draft = Self::manual(id, self.key(), self.observed_at(), self.game_version())?;
        draft = draft.set_faction_affinity(self.faction_affinity())?;
        for source in rows {
            let row = draft.add_commodity(source.commodity())?;
            draft.set_price(row, source.price())?;
            draft.set_stock(row, source.stock())?;
            draft.set_status(row, source.status())?;
        }
        if let Some(attachment) = self.attachment() {
            draft.edit_attachment(AttachmentEdit::Select(
                attachment.binding(),
                attachment.time(),
            ))?;
        }
        Ok(draft)
    }
}
