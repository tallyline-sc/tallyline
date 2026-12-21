// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Masked shop and location pairs for an explicit local draft.

use crate::capture_queue::ShopSource;
use crate::group_review::GroupReview;
use crate::scan_versions::{self, ScanVersions};
use std::collections::HashMap;
use std::sync::Arc;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CardNumbers, FieldSource, PreparedPanels, ShopChoice, ShopPreview, ShopPreviewRow,
};
use tallyline_reporting::api::model::{FieldOrigin, GroupingWindow, ReportGroup, ReportKey};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, PricePerScu, ScuQuantity};

/// A contributing queue page with both of its original redacted rasters.
#[derive(Debug)]
pub struct DraftPage {
    source: ShopSource,
    panels: Arc<PreparedPanels>,
    preview: Arc<ShopPreview>,
    names: Arc<[ShopChoice]>,
}

impl DraftPage {
    pub(crate) fn in_order<'a>(
        order: &[CaptureId],
        pages: impl Iterator<Item = (ShopSource, &'a Arc<ShopPreview>, &'a Arc<[ShopChoice]>)>,
    ) -> Option<Arc<[Self]>> {
        let mut by_capture = HashMap::with_capacity(order.len());
        for (source, preview, names) in pages {
            let (id, panels) = preview.capture()?;
            if id != source.capture()
                || by_capture
                    .insert(id, (source, panels, preview, names))
                    .is_some()
            {
                return None;
            }
        }
        if by_capture.len() != order.len() {
            return None;
        }
        order
            .iter()
            .map(|id| {
                let (source, panels, preview, names) = by_capture.remove(id)?;
                Some(Self {
                    source,
                    panels: Arc::clone(panels),
                    preview: Arc::clone(preview),
                    names: Arc::clone(names),
                })
            })
            .collect()
    }

    /// Identifies the queue image, original time and assignment.
    #[must_use]
    pub const fn source(&self) -> ShopSource {
        self.source
    }

    /// Returns each original layout index, candidate and name choice, including exclusions.
    pub fn cards(&self) -> impl Iterator<Item = (usize, &ShopPreviewRow, ShopChoice)> {
        self.preview
            .indices()
            .iter()
            .copied()
            .zip(self.preview.candidates())
            .zip(self.names.iter().copied())
            .map(|((index, row), choice)| (index, row, choice))
    }

    /// Returns original numeric alternatives for an eligible card, including exclusions.
    /// This evidence never authorises using an excluded card as a report value.
    #[must_use]
    pub fn numbers(&self, card_index: usize) -> Option<&CardNumbers> {
        self.preview.candidate_at(card_index)?;
        let numbers = self.preview.reading()?.numbers();
        let position = numbers
            .binary_search_by_key(&card_index, |fields| fields.card_index)
            .ok()?;
        numbers.get(position)
    }

    /// Returns the masked inputs without granting permission to upload them.
    #[must_use]
    pub fn panels(&self) -> &PreparedPanels {
        &self.panels
    }
}

/// A user's local selection, independent of deviation approval and release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShopValue<T> {
    pub(crate) value: T,
    pub(crate) source: Option<FieldSource>,
}

impl<T: Copy> ShopValue<T> {
    /// Returns the exact amount in the field's units.
    #[must_use]
    pub const fn value(&self) -> T {
        self.value
    }

    /// Distinguishes an unconfirmed reading from a typed correction.
    #[must_use]
    pub const fn origin(&self) -> FieldOrigin {
        match self.source {
            Some(_) => FieldOrigin::Recognized,
            None => FieldOrigin::User,
        }
    }

    /// Returns the selected card, or none for a typed correction.
    #[must_use]
    pub const fn source(&self) -> Option<FieldSource> {
        self.source
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Choices {
    pub(crate) price: Option<ShopValue<PricePerScu>>,
    pub(crate) stock: Option<ShopValue<ScuQuantity>>,
}

/// Read-only inputs to draft creation, independent of the live comparison.
pub struct DraftEvidence {
    pub(crate) pages: Arc<[DraftPage]>,
    pub(crate) key: ReportKey,
    pub(crate) group: Arc<ReportGroup>,
    pub(crate) window: GroupingWindow,
    pub(crate) review: Arc<GroupReview>,
    pub(crate) choices: HashMap<CommodityId, Choices>,
}

impl DraftEvidence {
    /// Returns the same rolling interval used to admit the contributing pages.
    #[must_use]
    pub const fn window(&self) -> GroupingWindow {
        self.window
    }

    /// Returns the original chronological membership independently of scroll order.
    #[must_use]
    pub fn group(&self) -> &ReportGroup {
        &self.group
    }

    /// Returns the terminal, side and launcher channel shared by the pages.
    #[must_use]
    pub const fn key(&self) -> ReportKey {
        self.key
    }

    /// Returns the group observation time independently of editing time.
    #[must_use]
    pub fn observed_at(&self) -> CaptureInstant {
        self.group.observed_at()
    }

    /// Dates scans in chronological order under their common frozen UEX assignment.
    /// Match versions to pages by capture identity, independently of scroll order.
    #[must_use]
    pub fn scan_versions<'history>(
        &self,
        history: &'history GameVersionHistory,
    ) -> Option<ScanVersions<'history>> {
        let environment = self.pages.first()?.source().environment();
        scan_versions::in_environment(&self.group, environment, history)
    }

    /// Returns all original alternatives, including fields without a choice.
    #[must_use]
    pub fn review(&self) -> &GroupReview {
        &self.review
    }

    /// Returns the applied price without inferring approval or confidence.
    #[must_use]
    pub fn price(&self, id: CommodityId) -> Option<ShopValue<PricePerScu>> {
        self.choices.get(&id)?.price
    }

    /// Returns the applied quantity, preserving explicit zero.
    #[must_use]
    pub fn stock(&self, id: CommodityId) -> Option<ShopValue<ScuQuantity>> {
        self.choices.get(&id)?.stock
    }

    /// Returns all contributing masked pairs in scroll order.
    #[must_use]
    pub fn pages(&self) -> &[DraftPage] {
        &self.pages
    }
}
