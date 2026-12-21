// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Joint scrollbar evidence for two independent drafts.

use crate::api::model::{
    OcrDraft, OcrDraftError, OcrMergePreview, OcrPage, PanelCopyFailure, PanelView,
};
use std::collections::HashMap;
use tallyline_recognition::api::{
    self as recognition,
    model::{OrderedCaptures, ScrollCoverage, ScrollPage},
};
use tallyline_shared_kernel::api::model::{CaptureId, ReportId};

/// A page in combined display order with its one-based address in the source draft.
#[derive(Debug, PartialEq, Eq)]
pub struct OcrPagePosition {
    source: ScrollPage,
    report: ReportId,
    number: usize,
}

impl OcrPagePosition {
    /// Returns the image identity used for gap endpoints.
    #[must_use]
    pub const fn capture(&self) -> CaptureId {
        self.source.capture()
    }

    /// Returns the original draft number.
    #[must_use]
    pub const fn report(&self) -> ReportId {
        self.report
    }

    /// Returns the page number as displayed in the original draft.
    #[must_use]
    pub const fn number(&self) -> usize {
        self.number
    }

    /// Returns whether the rail supplied a position for this page.
    #[must_use]
    pub const fn measured(&self) -> bool {
        self.source.thumb().is_some()
    }
}

/// Joint geometric evidence without any assertion about section visibility.
#[derive(Debug, PartialEq, Eq)]
pub struct OcrPageOrder {
    pages: Vec<OcrPagePosition>,
    coverage: ScrollCoverage,
}

impl OcrPageOrder {
    /// Returns the combined display order, with unmeasured pages last.
    #[must_use]
    pub fn pages(&self) -> &[OcrPagePosition] {
        &self.pages
    }

    /// Returns only the extent of the scrollbar track.
    #[must_use]
    pub const fn coverage(&self) -> &ScrollCoverage {
        &self.coverage
    }
}

impl OcrPage {
    pub(crate) fn scroll(&self, pair: PanelView) -> Result<ScrollPage, OcrDraftError> {
        let origin = self.image.origin();
        let thumb = self
            .geometry
            .saved_scroll(pair.shop)
            .map_err(|_| OcrDraftError::Invalid)?;
        Ok(ScrollPage::new(origin.id, origin.time.instant(), thumb))
    }
}

impl OcrMergePreview {
    /// Remeasures the combined list one verified panel pair at a time.
    ///
    /// # Errors
    /// Refuses a changed pair, inconsistent evidence or any missing panel.
    pub fn page_order(
        &self,
        current: &OcrDraft,
        other: &OcrDraft,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
    ) -> Result<OcrPageOrder, OcrDraftError> {
        let order = self.measure(current, other, read)?;
        let mut sources = HashMap::new();
        for report in [current, other] {
            for (index, page) in report.pages.iter().enumerate() {
                sources.insert(page.image.origin().id, (report.id, index + 1));
            }
        }
        let pages = order
            .pages()
            .iter()
            .map(|&source| {
                let (report, number) = sources
                    .remove(&source.capture())
                    .ok_or(OcrDraftError::Invalid)?;
                Ok(OcrPagePosition {
                    source,
                    report,
                    number,
                })
            })
            .collect::<Result<_, OcrDraftError>>()?;
        Ok(OcrPageOrder {
            pages,
            coverage: order.coverage().clone(),
        })
    }
}

impl<I: Copy + Eq> OcrMergePreview<I> {
    pub(crate) fn measure(
        &self,
        current: &OcrDraft,
        other: &OcrDraft<I>,
        mut read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
    ) -> Result<OrderedCaptures, OcrDraftError> {
        if Self::from_sources(current, other)? != *self {
            return Err(OcrDraftError::Conflict);
        }
        let mut scroll = Vec::with_capacity(self.pages());
        for page in current.pages.iter().chain(&other.pages) {
            scroll.push(page.scroll(read(page).map_err(OcrDraftError::Evidence)?)?);
        }
        recognition::order_captures(scroll).map_err(|_| OcrDraftError::Invalid)
    }
}
