// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit choices for one revision-bound comparison of local OCR drafts.

use crate::api::model::{
    CatalogueComparison, IncomingPages, OcrApproval, OcrChoices, OcrDifference, OcrDraft,
    OcrDraftError, OcrField, OcrFindings, OcrMergePreview, OcrPage, OcrPart, OcrReview, OcrSide,
    PanelCopyFailure, PanelView,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::OrderedCaptures;
use tallyline_shared_kernel::api::model::{
    AgeValidity, CommodityId, ObservationAgeSettings, ReportId, Timestamp,
};

/// Field decisions scoped to the two revisions in a saved comparison.
#[derive(Clone, Debug)]
pub struct OcrMergePlan<I = ReportId> {
    pair: Arc<OcrMergePreview<I>>,
    selected: Vec<Option<OcrSide>>,
}

impl OcrMergePlan {
    /// Selects one of the two compared reports.
    pub fn choose(&mut self, index: usize, report: ReportId) -> bool {
        let side = if report == self.pair.current() {
            OcrSide::Current
        } else if report == self.pair.other() {
            OcrSide::Other
        } else {
            return false;
        };
        self.select(index, side)
    }

    /// Returns the selected report for one displayed difference.
    #[must_use]
    pub fn selected(&self, index: usize) -> Option<ReportId> {
        self.side(index).map(|side| match side {
            OcrSide::Current => self.pair.current(),
            OcrSide::Other => self.pair.other(),
        })
    }
}

impl OcrMergePlan<IncomingPages> {
    /// Compares the chosen report with the checked worksheet before a queue handover.
    ///
    /// # Errors
    /// Refuses incompatible sources or inconsistent fields.
    pub fn incoming(
        current: &OcrDraft,
        other: &OcrDraft<IncomingPages>,
    ) -> Result<Self, OcrDraftError> {
        Ok(Self::new(Arc::new(OcrMergePreview::from_sources(
            current, other,
        )?)))
    }
}

impl<I: Copy + Eq> OcrMergePlan<I> {
    /// Starts with only the fields belonging to a single commodity row already assigned.
    #[must_use]
    pub fn new(pair: Arc<OcrMergePreview<I>>) -> Self {
        let selected = pair
            .differences()
            .iter()
            .map(|field| pair.only_side(field))
            .collect();
        Self { pair, selected }
    }

    /// Shares the exact comparison with a separate page-order request.
    #[must_use]
    pub fn shared_pair(&self) -> Arc<OcrMergePreview<I>> {
        Arc::clone(&self.pair)
    }

    /// Returns the precise comparison covered by these decisions.
    #[must_use]
    pub fn pair(&self) -> &OcrMergePreview<I> {
        &self.pair
    }

    /// Assigns a difference to one side unless the commodity occurs only on the opposite side.
    pub fn select(&mut self, index: usize, side: OcrSide) -> bool {
        let Some(field) = self.pair.differences().get(index) else {
            return false;
        };
        if self
            .pair
            .only_side(field)
            .is_some_and(|owner| owner != side)
        {
            return false;
        }
        let Some(slot) = self.selected.get_mut(index) else {
            return false;
        };
        *slot = Some(side);
        true
    }

    /// Returns the selected source for a difference.
    #[must_use]
    pub fn side(&self, index: usize) -> Option<OcrSide> {
        self.selected.get(index).copied().flatten()
    }

    /// Reports whether all differing working fields have an owner.
    #[must_use]
    pub fn resolved(&self) -> bool {
        self.selected.iter().all(Option::is_some)
    }

    /// Checks both stored revisions, their eligibility and the completeness of the decisions.
    ///
    /// # Errors
    /// Refuses a stale pair, unresolved choices or an expired observation.
    pub fn check(
        &self,
        current: &OcrDraft,
        other: &OcrDraft<I>,
        now: Timestamp,
    ) -> Result<(), OcrDraftError> {
        if !self.pair.matches(current, other.id) || !self.pair.matches_other(other) {
            return Err(OcrDraftError::Conflict);
        }
        if !self.resolved()
            || current.observation_age(ObservationAgeSettings::baseline(), now)
                == AgeValidity::TooOld
            || other.observation_age(ObservationAgeSettings::baseline(), now) == AgeValidity::TooOld
        {
            return Err(OcrDraftError::Invalid);
        }
        Ok(())
    }

    /// Measures the verified captures and assembles one set of reviewed working values.
    ///
    /// # Errors
    /// Refuses stale or incomplete choices, missing evidence and inconsistent pages.
    pub fn assemble(
        &self,
        current: &OcrDraft,
        other: &OcrDraft<I>,
        now: Timestamp,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
    ) -> Result<OcrPart, OcrDraftError> {
        self.check(current, other, now)?;
        let order = self.pair.measure(current, other, read)?;
        let choices = self.selected_rows(current, other, &order)?;
        let review = OcrReview::combined(current, other, &choices)?;
        let findings = OcrFindings::combined(&current.findings, &other.findings, &choices, &order);
        Ok(OcrPart {
            pages: order.pages().iter().map(|page| page.capture()).collect(),
            choices,
            review,
            findings,
        })
    }

    fn selected_rows(
        &self,
        current: &OcrDraft,
        other: &OcrDraft<I>,
        order: &OrderedCaptures,
    ) -> Result<BTreeMap<CommodityId, OcrChoices>, OcrDraftError> {
        let indices: HashMap<_, _> = order
            .pages()
            .iter()
            .enumerate()
            .map(|(index, page)| (page.capture(), index))
            .collect();
        let mut choices = combined_rows(current, other);
        for (field, selection) in self.pair.differences().iter().zip(&self.selected) {
            let id = field.commodity();
            let row = choices.get_mut(&id).ok_or(OcrDraftError::Invalid)?;
            let source = match selection {
                Some(OcrSide::Current) => &current.choices,
                Some(OcrSide::Other) => &other.choices,
                None => return Err(OcrDraftError::Invalid),
            }
            .get(&id)
            .ok_or(OcrDraftError::Invalid)?;
            match field {
                OcrDifference::Price { .. } => row.price = source.price,
                OcrDifference::Stock { .. } => row.stock = source.stock,
                OcrDifference::Sizes { .. } => row.sizes = source.sizes,
                OcrDifference::Status { .. } => row.status = source.status,
            }
        }
        for row in choices.values_mut() {
            row.sources
                .sort_unstable_by_key(|source| indices.get(&source.capture));
        }
        Ok(choices)
    }
}

impl OcrReview {
    fn combined<I>(
        current: &OcrDraft,
        other: &OcrDraft<I>,
        choices: &BTreeMap<CommodityId, OcrChoices>,
    ) -> Result<Self, OcrDraftError> {
        let (CaptureInstant::Certain(a), CaptureInstant::Certain(b)) =
            (current.observed_at, other.observed_at)
        else {
            return Err(OcrDraftError::Invalid);
        };
        let mut review = OcrReview {
            revision: current
                .review
                .revision
                .checked_add(other.review.revision)
                .and_then(|v| v.checked_add(1))
                .ok_or(OcrDraftError::Invalid)?,
            earlier: [&current.review, &other.review]
                .into_iter()
                .filter_map(|review| review.earlier.as_ref())
                .filter(|value| value.time < a.min(b))
                .min_by_key(|value| value.time)
                .cloned(),
            ..OcrReview::default()
        };
        review.retain_matching(&current.review, choices);
        review.retain_matching(&other.review, choices);
        Ok(review)
    }
}

impl OcrFindings {
    fn combined(
        current: &Self,
        other: &Self,
        choices: &BTreeMap<CommodityId, OcrChoices>,
        order: &OrderedCaptures,
    ) -> Self {
        let mut names = current.names;
        names.clipped |= other.names.clipped;
        names.ambiguous |= other.names.ambiguous;
        names.unbounded |= other.names.unbounded;
        let clipped: BTreeSet<_> = current
            .partial_only
            .iter()
            .chain(&other.partial_only)
            .copied()
            .filter(|id| !choices.contains_key(id))
            .collect();
        Self {
            scroll: order.coverage().clone(),
            full_coverage: false,
            names,
            partial_only: clipped.into_iter().collect(),
            repeated_cards: Vec::new(),
            catalogue: CatalogueComparison::NoReference,
        }
    }
}

fn combined_rows<I>(current: &OcrDraft, other: &OcrDraft<I>) -> BTreeMap<CommodityId, OcrChoices> {
    let mut rows = BTreeMap::new();
    for choices in [&current.choices, &other.choices] {
        for (&id, source) in choices {
            let row = rows.entry(id).or_insert_with(|| OcrChoices {
                sources: Vec::new(),
                price: source.price,
                stock: source.stock,
                status: source.status,
                sizes: source.sizes,
            });
            row.sources.extend_from_slice(&source.sources);
            if source.price.is_some_and(|field| field.source.is_none()) {
                row.price = source.price;
            }
            if source.stock.is_some_and(|field| field.source.is_none()) {
                row.stock = source.stock;
            }
        }
    }
    rows
}

impl OcrReview {
    pub(crate) fn retain_matching(
        &mut self,
        from: &Self,
        rows: &BTreeMap<CommodityId, OcrChoices>,
    ) {
        for (&id, row) in rows {
            retain(&mut self.major_prices, &from.major_prices, id, row.price);
            retain(&mut self.major_stocks, &from.major_stocks, id, row.stock);
            retain(
                &mut self.major_statuses,
                &from.major_statuses,
                id,
                row.status_field(),
            );
        }
    }
}

fn retain<T: Copy + Eq>(
    approvals: &mut BTreeMap<CommodityId, OcrApproval<T>>,
    previous: &BTreeMap<CommodityId, OcrApproval<T>>,
    id: CommodityId,
    selected: Option<OcrField<T>>,
) {
    if let Some(field) = selected
        && let Some(approval) = previous.get(&id)
        && approval.field.value == field.value
    {
        approvals.insert(id, OcrApproval { field, ..*approval });
    }
}
