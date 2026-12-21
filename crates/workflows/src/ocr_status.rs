// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit inventory status and its independent major deviation decision.

use super::{
    CommodityId, ManualReviewer, NonZeroU8, OcrApproval, OcrDraft, OcrDraftError,
    ReferenceSnapshot, StatusAssessment, Timestamp,
};
use crate::api::model::{OcrChoices, OcrField, ShopComparison};
use crate::shop_comparison::Comparisons;
use tallyline_reporting::api::model::Deviation;

impl OcrChoices {
    /// Returns the manually selected code without assigning it to an OCR source.
    #[must_use]
    pub fn status_field(&self) -> Option<OcrField<NonZeroU8>> {
        self.status.map(|value| OcrField {
            value,
            source: None,
        })
    }
}

impl OcrDraft {
    pub(super) fn check_status<'a>(
        &self,
        value: NonZeroU8,
        policy: &ManualReviewer,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<Comparisons<'a>, OcrDraftError> {
        let checks = self.current_comparisons(policy, snapshot, now)?;
        if !checks.contains_status(value) {
            return Err(OcrDraftError::Invalid);
        }
        Ok(checks)
    }

    pub(super) fn change_status(
        &mut self,
        id: CommodityId,
        value: Option<NonZeroU8>,
    ) -> Result<(), OcrDraftError> {
        let row = self.choices.get_mut(&id).ok_or(OcrDraftError::Invalid)?;
        if row.status == value {
            return Err(OcrDraftError::Invalid);
        }
        self.review.major_statuses.remove(&id);
        row.status = value;
        Ok(())
    }

    /// Checks the explicit code, commodity and frozen assignment against a saved decision.
    #[must_use]
    pub fn status_confirmed(&self, id: CommodityId, row: &ShopComparison) -> bool {
        let (Some(approval), Some(status)) = (self.review.major_statuses.get(&id), row.status())
        else {
            return false;
        };
        status.row() == id
            && status.deviation() == Deviation::Major
            && approval.matches(
                self,
                self.choices.get(&id).and_then(OcrChoices::status_field),
                row,
                Some(status.value()),
            )
    }

    pub(super) fn confirm_status(
        &mut self,
        shown: StatusAssessment<CommodityId>,
        policy: &ManualReviewer,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<(), OcrDraftError> {
        let id = shown.row();
        let field = self
            .choices
            .get(&id)
            .and_then(OcrChoices::status_field)
            .ok_or(OcrDraftError::Invalid)?;
        let current = self
            .check_status(field.value, policy, snapshot, now)?
            .status(id, field.value);
        if current.value() != shown.value()
            || current.deviation() != shown.deviation()
            || current.reference() != shown.reference()
            || current.reference_outdated() != shown.reference_outdated()
        {
            return Err(OcrDraftError::Conflict);
        }
        if current.deviation() != Deviation::Major || self.review.major_statuses.contains_key(&id) {
            return Err(OcrDraftError::Invalid);
        }
        self.review.major_statuses.insert(
            id,
            OcrApproval {
                key: self.key,
                environment: snapshot.environment(),
                field,
            },
        );
        Ok(())
    }
}
