// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Group review of the original readings from a queue comparison.

use crate::capture_queue::{CaptureQueue, ShopSource};
use crate::draft_evidence::DraftPage;
use crate::group_review::GroupReview;
use crate::observed_commodity;
use crate::shop_worksheet::ShopWorksheet;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tallyline_recognition::api::StitchingService;
use tallyline_recognition::api::model::{
    LocationHints, NameDecision, ShopChoice, ShopPreview, ShopTerminalRefusal, ShopTerminals,
};
use tallyline_reference_data::api::model::{NameSettings, ReferenceSnapshot};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{GroupingWindow, ReportGroup, ReportKey};
use tallyline_shared_kernel::api::model::{CaptureId, TerminalId, Timestamp};

/// A terminal assessment retaining the exact preview and catalogue checked together.
#[derive(Debug)]
pub struct CheckedShop {
    snapshot: Arc<ReferenceSnapshot>,
    preview: Arc<ShopPreview>,
    terminals: ShopTerminals,
}

impl CheckedShop {
    /// Returns the shared catalogue bound to this terminal assessment.
    #[must_use]
    pub const fn catalogue(&self) -> &Arc<ReferenceSnapshot> {
        &self.snapshot
    }

    /// Returns the terminal candidates bound to this reading.
    #[must_use]
    pub const fn terminals(&self) -> &ShopTerminals {
        &self.terminals
    }

    /// Assesses every possible terminal on the captured side without selecting one.
    ///
    /// # Errors
    /// Refuses missing, contradictory or excessive evidence.
    pub fn assess(
        capture: CaptureId,
        snapshot: Arc<ReferenceSnapshot>,
        now: Timestamp,
        hints: &LocationHints,
        preview: Arc<ShopPreview>,
    ) -> Result<Self, ShopTerminalRefusal> {
        let terminals = ShopTerminals::assess(capture, &snapshot, now, hints, &preview)?;
        Ok(Self {
            snapshot,
            preview,
            terminals,
        })
    }
}

/// A checked queue image with an explicitly chosen terminal.
#[derive(Clone)]
pub struct SelectedShop {
    source: ShopSource,
    checked: Arc<CheckedShop>,
    choices: Arc<[ShopChoice]>,
}

impl CaptureQueue {
    /// Binds the chosen terminal to the queue's current assignment and capture time.
    #[must_use]
    pub fn select_shop(
        &self,
        id: CaptureId,
        checked: &Arc<CheckedShop>,
        terminal: TerminalId,
    ) -> Option<SelectedShop> {
        let source = self.reviewed_shop_source(id, &checked.terminals, terminal)?;
        let choices = vec![ShopChoice::Pending; checked.preview.candidates().len()].into();
        Some(SelectedShop {
            source,
            checked: Arc::clone(checked),
            choices,
        })
    }
}

impl SelectedShop {
    /// Identifies the queue image, trade side and terminal contributing to the group.
    #[must_use]
    pub const fn source(&self) -> ShopSource {
        self.source
    }

    /// Returns the catalogue used to verify this selection.
    #[must_use]
    pub fn snapshot(&self) -> &ReferenceSnapshot {
        &self.checked.snapshot
    }

    /// Binds choices only to the same immutable preview, including its row order.
    #[must_use]
    pub fn with_choices(
        mut self,
        preview: &Arc<ShopPreview>,
        choices: Arc<[ShopChoice]>,
    ) -> Option<Self> {
        if !Arc::ptr_eq(preview, &self.checked.preview)
            || choices.len() != preview.candidates().len()
        {
            return None;
        }
        for (&choice, row) in choices.iter().zip(preview.candidates()) {
            if let ShopChoice::Selected(id) = choice
                && (!matches!(&row.commodity.value, NameDecision::Ambiguous(ids) if ids.contains(&id))
                    || self.checked.snapshot.commodity(id).is_none())
            {
                return None;
            }
        }
        self.choices = choices;
        Some(self)
    }

    /// Groups compatible images against one shared catalogue without editing a report.
    #[must_use]
    pub fn review_with(&self, other: &Self, now: Timestamp) -> Option<GroupReview> {
        Self::review_group(&[self, other], GroupingWindow::default(), now)
    }

    /// Checks consecutive capture times before ordering the selected cards by scroll position.
    #[must_use]
    pub fn review_group(
        pages: &[&Self],
        window: GroupingWindow,
        now: Timestamp,
    ) -> Option<GroupReview> {
        Self::checked_group(pages, window, now).map(|(_, review)| review)
    }

    /// Opens a local worksheet without creating a Report or preselecting any value.
    #[must_use]
    pub fn worksheet(
        pages: &[&Self],
        window: GroupingWindow,
        now: Timestamp,
    ) -> Option<ShopWorksheet> {
        let (group, review) = Self::checked_group(pages, window, now)?;
        let first = *pages.first()?;
        let source = first.source;
        let key = ReportKey::new(source.terminal(), source.side(), source.channel()).ok()?;
        let originals = DraftPage::in_order(
            review.pages(),
            pages
                .iter()
                .map(|page| (page.source, &page.checked.preview, &page.choices)),
        );
        Some(ShopWorksheet::new(
            key,
            window,
            group,
            review,
            originals,
            Arc::clone(&first.checked.snapshot),
            now,
        ))
    }

    fn checked_group(
        pages: &[&Self],
        window: GroupingWindow,
        now: Timestamp,
    ) -> Option<(ReportGroup, GroupReview)> {
        let first = *pages.first()?;
        let group = first.compatible_group(pages, window)?;
        let selections = pages
            .iter()
            .map(|page| page.checked.preview.select_names(&page.choices))
            .collect::<Option<Vec<_>>>()?;
        let mut numbers = HashMap::with_capacity(pages.len());
        let mut scans = Vec::with_capacity(pages.len());
        for (page, selection) in pages.iter().zip(&selections) {
            let id = page.source.capture();
            numbers.insert(id, page.checked.preview.reading()?.numbers());
            scans.push(selection.scan(id, page.source.time().instant())?);
        }
        let scan = StitchingService::new(first.source.side())
            .stitch_preview(&scans)
            .ok()?;
        if scan.rows().iter().any(|row| row.name().unique().is_none()) {
            return None;
        }
        let observations =
            observed_commodity::collect(&scan, |capture| numbers.get(&capture).copied())?;
        let review = GroupReview::assess(
            first.source.terminal(),
            &scan,
            &first.checked.snapshot,
            now,
            NameSettings::default(),
            observations,
        );
        Some((group, review))
    }

    fn compatible_group(&self, pages: &[&Self], window: GroupingWindow) -> Option<ReportGroup> {
        let mut readings = HashSet::with_capacity(pages.len());
        let mut pairs = HashSet::new();
        let mut scans = Vec::with_capacity(pages.len());
        for page in pages {
            if page.source.environment() != self.source.environment()
                || !Arc::ptr_eq(&page.checked.snapshot, &self.checked.snapshot)
                || !readings.insert(Arc::as_ptr(&page.checked.preview))
                || page
                    .checked
                    .preview
                    .capture()
                    .is_some_and(|(_, panels)| !pairs.insert(Arc::as_ptr(panels)))
            {
                return None;
            }
            scans.push(page.source.grouping_scan());
        }
        let [group] = ReportGrouper::new(window)
            .group(scans)
            .ok()?
            .try_into()
            .ok()?;
        Some(group)
    }
}
