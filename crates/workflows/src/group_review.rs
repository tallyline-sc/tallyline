// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editor hints for the verified pages of one report group.

use crate::observed_commodity::ObservedCommodity;
use crate::ocr_draft::OcrFindings;
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{
    CatalogueComparison, NameDecision, ScrollCoverage, StitchedScan, TerminalResolutionSettings,
};
use tallyline_reference_data::api::model::{NameSettings, ReferenceSnapshot};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, TerminalId, Timestamp};

/// Read-only group evidence, independent of any decision to mark a commodity missing.
#[derive(Debug, PartialEq)]
pub struct GroupReview {
    pages: Vec<CaptureId>,
    observations: Vec<ObservedCommodity>,
    findings: OcrFindings,
}

impl GroupReview {
    pub(crate) fn assess(
        terminal: TerminalId,
        scan: &StitchedScan<'_>,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
        names: NameSettings,
        observations: Vec<ObservedCommodity>,
    ) -> Self {
        let coverage = scan.coverage();
        let order = coverage.order();
        let settings = TerminalResolutionSettings::default().with_names(names);
        let catalogue = TerminalResolver::new(snapshot, now, settings).compare_catalogue(
            snapshot.environment(),
            terminal,
            scan,
        );
        Self {
            pages: order.pages().iter().map(|page| page.capture()).collect(),
            observations,
            findings: OcrFindings {
                scroll: order.coverage().clone(),
                full_coverage: coverage.full_coverage(),
                names: scan.name_uncertainty(),
                partial_only: scan.partial_only().collect(),
                repeated_cards: scan
                    .rows()
                    .iter()
                    .filter_map(|row| match row.name() {
                        NameDecision::Unique(id) if row.has_repeated_capture() => Some(*id),
                        NameDecision::Unique(_)
                        | NameDecision::Ambiguous(_)
                        | NameDecision::Unmatched
                        | NameDecision::LimitExceeded => None,
                    })
                    .collect(),
                catalogue,
            },
        }
    }

    /// Returns capture identities in resolved reading order.
    #[must_use]
    pub fn pages(&self) -> &[CaptureId] {
        &self.pages
    }

    /// Lists complete, eligible cards grouped by resolved name in first appearance order.
    #[must_use]
    pub fn observations(&self) -> &[ObservedCommodity] {
        &self.observations
    }

    /// Describes the measured track independently of the visible sections.
    #[must_use]
    pub const fn scroll(&self) -> &ScrollCoverage {
        &self.findings.scroll
    }

    /// Indicates whether the track and all required sections are covered.
    #[must_use]
    pub const fn full_coverage(&self) -> bool {
        self.findings.full_coverage
    }

    /// Returns the same coverage and catalogue findings used by saved drafts.
    #[must_use]
    pub const fn findings(&self) -> &OcrFindings {
        &self.findings
    }

    /// Summarises incomplete evidence independently of manual entries.
    #[must_use]
    pub fn possibly_incomplete(&self) -> bool {
        self.findings.possibly_incomplete()
    }

    /// Indicates whether any name is cut off even though its card is visible.
    #[must_use]
    pub const fn has_clipped_name(&self) -> bool {
        self.findings.names.clipped
    }

    /// Indicates whether a name without bounded candidates precludes absence hints.
    #[must_use]
    pub const fn has_unbounded_name(&self) -> bool {
        self.findings.names.unbounded
    }

    /// Indicates whether at least one bounded name still requires an explicit choice.
    #[must_use]
    pub const fn has_ambiguous_name(&self) -> bool {
        self.findings.names.ambiguous
    }

    /// Lists identifiable commodities seen only on partial cards.
    #[must_use]
    pub fn partial_only(&self) -> &[CommodityId] {
        &self.findings.partial_only
    }

    /// Lists goods with conflicting card identities on a single page.
    #[must_use]
    pub fn repeated_cards(&self) -> &[CommodityId] {
        &self.findings.repeated_cards
    }

    /// Reports observations from scans independently of any manual entries.
    #[must_use]
    pub const fn catalogue(&self) -> &CatalogueComparison {
        &self.findings.catalogue
    }
}
