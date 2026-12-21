// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review decisions bound to the displayed OCR evidence.

use crate::api::model::{OcrDraft, OcrDraftError, OcrSource, OcrVersion, OcrVersionApproval};
use crate::ocr_price::{OcrApproval, OcrPrice, OcrStock};
use std::collections::BTreeMap;
use std::num::NonZeroU8;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{CaptureInstant, VersionAtCapture};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::{PriceAssessment, StatusAssessment, StockAssessment};
use tallyline_shared_kernel::api::model::{
    AgeConfirmation, AgeValidity, CommodityId, ObservationAgeSettings, PricePerScu, ScuQuantity,
    Timestamp,
};

#[path = "ocr_selection.rs"]
mod selection;
#[path = "ocr_status.rs"]
mod status;

impl From<VersionAtCapture<'_>> for OcrVersion {
    fn from(value: VersionAtCapture<'_>) -> Self {
        match value {
            VersionAtCapture::Unknown => Self::Unknown,
            VersionAtCapture::Certain(label) => Self::Certain(label.as_str().to_owned()),
            VersionAtCapture::Provisional(label) => Self::Provisional(label.as_str().to_owned()),
            VersionAtCapture::Uncertain {
                version,
                alternative,
            } => Self::Uncertain(
                version.as_str().to_owned(),
                alternative.map(|label| label.as_str().to_owned()),
            ),
        }
    }
}

/// A correction and the patch evidence for that instant in the frozen UEX environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrEarlier {
    /// Explicit time before the oldest capture.
    pub time: Timestamp,
    /// Version evidence at the time of the correction.
    pub version: OcrVersion,
    /// The user explicitly accepted a permanent block for this observation.
    pub recorded_expired: bool,
}

/// Saved decisions and the identity of the complete displayed snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OcrReview {
    /// Monotonically increasing revision, zero for the original worksheet.
    pub revision: u64,
    /// Commitment to the report, decisions and original page records.
    pub binding: [u8; 32],
    /// Earlier user observation, independent of the original capture records.
    pub earlier: Option<OcrEarlier>,
    /// Selected publication for an uncertain game version.
    pub version: Option<OcrVersionApproval>,
    /// Latest explicit age decision, subject to the current limits.
    pub age: Option<AgeConfirmation>,
    /// Confirmed major deviations, independent of other recognition decisions.
    pub major_prices: BTreeMap<CommodityId, OcrPrice>,
    /// Confirmed major stock deviations, independent of price decisions.
    pub major_stocks: BTreeMap<CommodityId, OcrStock>,
    /// Confirmed major status deviations for explicit codes.
    pub major_statuses: BTreeMap<CommodityId, OcrApproval<NonZeroU8>>,
}

/// One explicit user action on an open OCR report.
#[derive(Clone, Copy)]
pub enum OcrDecision<'a> {
    /// Confirm the displayed version for the whole report.
    ConfirmVersion(&'a OcrVersionApproval),
    /// Confirm the age under the settings displayed to the user.
    ConfirmAge(ObservationAgeSettings),
    /// Move the effective observation earlier and reconsider the game version.
    ObserveEarlier(Timestamp),
    /// Record an earlier time after the permanent age warning was displayed.
    RecordExpired(Timestamp),
    /// Replace the working price with this commodity's literal card price.
    ChoosePrice(CommodityId, OcrSource),
    /// Replace the working stock with this commodity's literal card quantity.
    ChooseStock(CommodityId, OcrSource),
    /// Adopt this card’s complete size set or omit the set.
    ChooseSizes(CommodityId, Option<OcrSource>),
    /// Change the working price manually or clear it.
    CorrectPrice(CommodityId, Option<PricePerScu>),
    /// Change the working stock manually or clear it.
    CorrectStock(CommodityId, Option<ScuQuantity>),
    /// Choose a status from the catalogue for this side.
    SetStatus {
        /// Working row.
        id: CommodityId,
        /// Inventory status code.
        value: NonZeroU8,
        /// Current environment mapping and comparison rules.
        policy: &'a ManualReviewer,
        /// Displayed vocabulary.
        snapshot: &'a ReferenceSnapshot,
    },
    /// Remove the explicit status without changing SCU.
    ClearStatus(CommodityId),
    /// Confirm a displayed major status deviation.
    ConfirmStatus {
        /// Displayed status and reference.
        shown: &'a StatusAssessment<CommodityId>,
        /// Comparison rules on that screen.
        policy: &'a ManualReviewer,
        /// Displayed catalogue and prior values.
        snapshot: &'a ReferenceSnapshot,
    },
    /// Confirm one displayed major stock deviation.
    ConfirmStock {
        /// Assessment on the confirmation screen.
        shown: &'a StockAssessment<CommodityId>,
        /// Comparison rules on that screen.
        policy: &'a ManualReviewer,
        /// Immutable catalogue and prior values used by the comparison.
        snapshot: &'a ReferenceSnapshot,
    },
    /// Confirm one displayed major price deviation.
    ConfirmPrice {
        /// Assessment on the confirmation screen.
        shown: &'a PriceAssessment<CommodityId>,
        /// Comparison rules on that screen.
        policy: &'a ManualReviewer,
        /// Immutable catalogue and prior values used by the comparison.
        snapshot: &'a ReferenceSnapshot,
    },
}

impl<I> OcrDraft<I> {
    /// Returns the oldest observation used by the age policy.
    #[must_use]
    pub fn observation_time(&self) -> Timestamp {
        let (CaptureInstant::Certain(time) | CaptureInstant::Uncertain(time)) = self.observed_at;
        self.review
            .earlier
            .as_ref()
            .map_or(time, |value| value.time)
    }

    /// Returns whether an explicit expiry decision prevents further changes.
    #[must_use]
    pub fn recorded_expired(&self) -> bool {
        self.review
            .earlier
            .as_ref()
            .is_some_and(|earlier| earlier.recorded_expired)
    }

    /// Reassesses the stored decision under the current policy and clock.
    #[must_use]
    pub fn observation_age(&self, settings: ObservationAgeSettings, now: Timestamp) -> AgeValidity {
        if self.recorded_expired() {
            return AgeValidity::TooOld;
        }
        settings.assess(self.observation_time(), self.review.age, now)
    }
}

impl OcrDraft {
    pub(crate) fn matches_view(&self, shown: &Self) -> bool {
        self.id == shown.id
            && self.review == shown.review
            && self.observed_at == shown.observed_at
            && self.created_at == shown.created_at
            && self.key == shown.key
            && self.choices == shown.choices
            && self.findings == shown.findings
            && self.pages.len() == shown.pages.len()
            && self
                .pages
                .iter()
                .zip(&shown.pages)
                .all(|(page, displayed)| {
                    page.digest == displayed.digest
                        && page.image.origin() == displayed.image.origin()
                        && page.image.assignment() == displayed.image.assignment()
                        && page.geometry == displayed.geometry
                        && page.version == displayed.version
                        && page.cards == displayed.cards
                })
    }

    /// Computes a decision on the freshly loaded report at the point of saving.
    ///
    /// # Errors
    /// Refuses a stale view or a decision that does not apply to the current observation.
    pub fn decide(
        &mut self,
        shown: &Self,
        decision: OcrDecision<'_>,
        now: Timestamp,
        history: impl FnOnce() -> Result<GameVersionHistory, OcrDraftError>,
    ) -> Result<(), OcrDraftError> {
        if !self.matches_view(shown) {
            return Err(OcrDraftError::Conflict);
        }
        if self.observation_age(ObservationAgeSettings::baseline(), now) == AgeValidity::TooOld {
            return Err(OcrDraftError::Invalid);
        }
        let revision = self
            .review
            .revision
            .checked_add(1)
            .ok_or(OcrDraftError::Invalid)?;
        match decision {
            OcrDecision::ConfirmVersion(selected) => self.confirm_version(&history()?, selected)?,
            OcrDecision::ConfirmAge(settings) => {
                if self.observation_age(settings, now) != AgeValidity::Unconfirmed {
                    return Err(OcrDraftError::Invalid);
                }
                self.review.age = Some(
                    AgeConfirmation::new(self.observation_time(), now)
                        .map_err(|_| OcrDraftError::Invalid)?,
                );
            }
            OcrDecision::ChoosePrice(id, source) => self.choose_price(id, source)?,
            OcrDecision::ChooseStock(id, source) => self.choose_stock(id, source)?,
            OcrDecision::ChooseSizes(id, source) => self.choose_sizes(id, source)?,
            OcrDecision::CorrectPrice(id, value) => self.correct_price(id, value)?,
            OcrDecision::CorrectStock(id, value) => self.correct_stock(id, value)?,
            OcrDecision::SetStatus {
                id,
                value,
                policy,
                snapshot,
            } => {
                self.check_status(value, policy, snapshot, now)?;
                self.change_status(id, Some(value))?;
            }
            OcrDecision::ClearStatus(id) => self.change_status(id, None)?,
            OcrDecision::ConfirmStatus {
                shown,
                policy,
                snapshot,
            } => {
                self.confirm_status(*shown, policy, snapshot, now)?;
            }
            OcrDecision::ConfirmStock {
                shown,
                policy,
                snapshot,
            } => {
                self.confirm_stock(*shown, policy, snapshot, now)?;
            }
            OcrDecision::ConfirmPrice {
                shown,
                policy,
                snapshot,
            } => {
                self.confirm_price(*shown, policy, snapshot, now)?;
            }
            OcrDecision::ObserveEarlier(time) | OcrDecision::RecordExpired(time) => {
                let expired =
                    ObservationAgeSettings::hard_cutoff(now).is_some_and(|cutoff| time < cutoff);
                if time >= self.observation_time()
                    || time > now
                    || expired != matches!(decision, OcrDecision::RecordExpired(_))
                {
                    return Err(OcrDraftError::Invalid);
                }
                let environment = self.reference_environment().ok_or(OcrDraftError::Invalid)?;
                let version = history()?
                    .at_capture(environment, CaptureInstant::Certain(time))
                    .ok_or(OcrDraftError::Invalid)?
                    .into();
                self.review.earlier = Some(OcrEarlier {
                    time,
                    version,
                    recorded_expired: expired,
                });
                self.review.version = None;
                self.review.age = None;
            }
        }
        self.review.revision = revision;
        Ok(())
    }
}
