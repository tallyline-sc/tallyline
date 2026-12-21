// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Partition of saved evidence at an explicit boundary in capture time.

use crate::api::model::{
    CatalogueComparison, OcrChoices, OcrDraft, OcrDraftError, OcrFindings, OcrPage, OcrReview,
    OcrSource, PanelCopyFailure, PanelView,
};
use std::collections::{BTreeMap, HashSet};
use tallyline_recognition::api as recognition;
use tallyline_recognition::api::model::ScrollPage;
use tallyline_shared_kernel::api::model::{
    AgeValidity, CaptureId, CommodityId, ObservationAgeSettings, Timestamp,
};

/// A checked group of original pages, with its own findings and review decisions.
pub struct OcrPart {
    /// Ordered capture identities in this part.
    pub pages: Vec<CaptureId>,
    /// Original alternatives and working fields assigned to this part.
    pub choices: BTreeMap<CommodityId, OcrChoices>,
    /// Decisions that still match the retained fields.
    pub review: OcrReview,
    /// Recomputed track extent without a claim about unseen sections.
    pub findings: OcrFindings,
}

impl OcrDraft {
    /// Lists original page indices by observation time, breaking ties by capture identity.
    #[must_use]
    pub fn chronological_pages(&self) -> Vec<usize> {
        let mut pages: Vec<_> = self.pages.iter().enumerate().collect();
        pages.sort_unstable_by_key(|(_, page)| {
            let origin = page.image.origin();
            (origin.time.timestamp(), origin.id)
        });
        pages.into_iter().map(|(index, _)| index).collect()
    }

    /// Checks the split against the displayed revision at the point of saving.
    ///
    /// # Errors
    /// Refuses a stale view or a draft past its hard age limit.
    pub fn check_split(&self, shown: &Self, now: Timestamp) -> Result<(), OcrDraftError> {
        if !self.matches_view(shown) {
            return Err(OcrDraftError::Conflict);
        }
        if self.observation_age(ObservationAgeSettings::baseline(), now) == AgeValidity::TooOld {
            return Err(OcrDraftError::Invalid);
        }
        Ok(())
    }

    /// Keeps the first captures in the open draft and assigns the rest to a separate draft.
    ///
    /// # Errors
    /// Refuses an empty part, missing evidence, unsupported geometry or an exhausted revision.
    pub fn split_at_capture(
        &self,
        keep: usize,
        mut read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
    ) -> Result<[OcrPart; 2], OcrDraftError> {
        if !(1..self.pages.len()).contains(&keep) {
            return Err(OcrDraftError::Invalid);
        }
        let chronological = self.chronological_pages();
        let retained: HashSet<_> = chronological.into_iter().take(keep).collect();
        let mut first = Vec::new();
        let mut second = Vec::new();
        for (index, page) in self.pages.iter().enumerate() {
            let scroll = page.scroll(read(page).map_err(OcrDraftError::Evidence)?)?;
            if retained.contains(&index) {
                first.push(scroll);
            } else {
                second.push(scroll);
            }
        }
        Ok([self.part(first, true)?, self.part(second, false)?])
    }

    fn part(&self, pages: Vec<ScrollPage>, original: bool) -> Result<OcrPart, OcrDraftError> {
        let order = recognition::order_captures(pages).map_err(|_| OcrDraftError::Invalid)?;
        let pages: Vec<_> = order.pages().iter().map(|page| page.capture()).collect();
        let members: HashSet<_> = pages.iter().copied().collect();
        let choices: BTreeMap<_, _> = self
            .choices
            .iter()
            .filter_map(|(&id, row)| row.partition(&members, original).map(|values| (id, values)))
            .collect();
        let revision = self
            .review
            .revision
            .checked_add(1)
            .ok_or(OcrDraftError::Invalid)?;
        let mut review = OcrReview {
            revision,
            earlier: self.review.earlier.clone(),
            ..OcrReview::default()
        };
        review.retain_matching(&self.review, &choices);
        let mut names = self.findings.names;
        names.unbounded |= !self.findings.partial_only.is_empty();
        let findings = OcrFindings {
            scroll: order.coverage().clone(),
            full_coverage: false,
            names,
            partial_only: Vec::new(),
            repeated_cards: Vec::new(),
            catalogue: CatalogueComparison::NoReference,
        };
        Ok(OcrPart {
            pages,
            choices,
            review,
            findings,
        })
    }
}

impl OcrChoices {
    fn partition(&self, members: &HashSet<CaptureId>, original: bool) -> Option<Self> {
        let here = |source: &OcrSource| members.contains(&source.capture);
        let sources: Vec<_> = self.sources.iter().copied().filter(here).collect();
        if sources.is_empty() {
            return None;
        }
        let manual = original || sources.len() == self.sources.len();
        let belongs = |source: Option<OcrSource>| source.as_ref().map_or(manual, here);
        Some(Self {
            sources,
            price: self.price.filter(|field| belongs(field.source)),
            stock: self.stock.filter(|field| belongs(field.source)),
            sizes: self.sizes.filter(here),
            status: self.status.filter(|_| manual),
        })
    }
}
