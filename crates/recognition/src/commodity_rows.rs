// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commodity sources across the pages of a resolved report group.

use std::collections::{BTreeMap, BTreeSet};

use crate::card_field::{CardField, FieldSource};
use crate::card_layout::CardLayout;
use crate::commodity_name::NameDecision;
use crate::confidence::{Confidence, SendThreshold};
use crate::scroll_coverage::{ScrollError, ScrollPage, sort_pages};
use crate::section_coverage::{SectionAssignment, SectionCoverage, assign_sorted};
use crate::shop_sections::ShopReading;
use crate::stitching::{StitchError, StitchedField, stitch_field};
use tallyline_shared_kernel::api::model::{CommodityId, TradeSide};

/// Supplied names do not describe the shop's original card list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanError {
    /// Each original candidate needs exactly one name decision.
    CardCount,
    /// A zero identifier cannot identify a commodity.
    InvalidCommodity,
    /// The original page supplied more than 16,384 candidate identities.
    CandidateLimit,
}

pub(crate) struct CandidateBudget(usize);

impl CandidateBudget {
    pub(crate) fn new() -> Self {
        Self(16_384)
    }

    pub(crate) fn admit(&mut self, name: &NameDecision) -> Result<(), ScanError> {
        self.0 = self
            .0
            .checked_sub(name.candidates().len())
            .ok_or(ScanError::CandidateLimit)?;
        if name.candidates().contains(&CommodityId(0)) {
            return Err(ScanError::InvalidCommodity);
        }
        Ok(())
    }
}

/// One shop reading with global name decisions in original candidate order.
#[derive(Debug)]
pub struct Scan<'a> {
    page: ScrollPage,
    shop: &'a ShopReading,
    names: &'a [NameDecision],
    sources: Vec<(FieldSource, &'a NameDecision)>,
    selected: Option<&'a BTreeMap<usize, NameDecision>>,
}

impl<'a> Scan<'a> {
    /// Binds the shop and each name to their capture.
    ///
    /// # Errors
    /// Refuses misaligned counts, zero identities and more than 16,384 candidates per scan.
    pub fn new(
        page: ScrollPage,
        shop: &'a ShopReading,
        names: &'a [NameDecision],
    ) -> Result<Self, ScanError> {
        if names.len() != shop.cards.len() {
            return Err(ScanError::CardCount);
        }
        let mut budget = CandidateBudget::new();
        for name in names {
            budget.admit(name)?;
        }
        let sources = shop
            .uncontested_positions()
            .map(|card| {
                let name = names.get(card.index).ok_or(ScanError::CardCount)?;
                Ok((card.source(page.capture(), page.instant()), name))
            })
            .collect::<Result<_, ScanError>>()?;
        Ok(Self {
            page,
            shop,
            names,
            sources,
            selected: None,
        })
    }

    pub(crate) fn with_selection(
        mut self,
        included: &BTreeSet<usize>,
        selected: &'a BTreeMap<usize, NameDecision>,
    ) -> Self {
        self.sources
            .retain(|(source, _)| included.contains(&source.card_index()));
        self.selected = Some(selected);
        self
    }

    fn name(
        &self,
        index: usize,
        original: &'a NameDecision,
        coverage: &SectionCoverage,
    ) -> &'a NameDecision {
        if let Some(selected) = self.selected.and_then(|choices| choices.get(&index))
            && coverage
                .assignment(self.page.capture(), index)
                .and_then(SectionAssignment::row_section)
                .is_some()
        {
            return selected;
        }
        original
    }
}

/// A commodity and the complete cards that supplied it.
#[derive(Debug)]
pub struct CommodityRow<'a> {
    name: &'a NameDecision,
    sources: Vec<FieldSource>,
}

impl CommodityRow<'_> {
    /// Compares the available values of one field from the original card sources.
    ///
    /// # Errors
    /// Requires a resolved commodity, distinct captures and at least one value.
    pub fn compare_field<T: Eq>(
        &self,
        threshold: SendThreshold,
        mut read: impl FnMut(FieldSource) -> Option<(T, Confidence)>,
    ) -> Result<StitchedField<T>, StitchError> {
        let NameDecision::Unique(id) = self.name else {
            return Err(StitchError::UnresolvedCommodity);
        };
        if self.has_repeated_capture() {
            return Err(StitchError::DuplicateCapture);
        }
        let fields = self
            .sources
            .iter()
            .filter_map(|&source| {
                let (value, confidence) = read(source)?;
                Some(CardField::new(source, *id, value, confidence))
            })
            .collect();
        stitch_field(fields, threshold)
    }

    /// Indicates whether more than one complete card came from one capture.
    #[must_use]
    pub fn has_repeated_capture(&self) -> bool {
        self.sources
            .array_windows()
            .any(|[a, b]| a.capture() == b.capture())
    }

    /// Returns the original global resolution.
    #[must_use]
    pub const fn name(&self) -> &NameDecision {
        self.name
    }

    /// Returns the sources in scroll and screen order.
    #[must_use]
    pub fn sources(&self) -> &[FieldSource] {
        &self.sources
    }
}

/// Card identities and scroll evidence from one report group.
#[derive(Debug)]
pub struct StitchedScan<'a> {
    agreed_side: Option<TradeSide>,
    coverage: SectionCoverage,
    evidence: NameObservations,
    rows: Vec<CommodityRow<'a>>,
}

impl<'a> StitchedScan<'a> {
    /// Returns the selected side when no capture contradicts it.
    #[must_use]
    pub const fn agreed_side(&self) -> Option<TradeSide> {
        self.agreed_side
    }

    pub(crate) fn candidates(&self) -> &BTreeSet<CommodityId> {
        &self.evidence.candidates
    }

    /// Returns whether any clipped card has no usable name line.
    #[must_use]
    pub const fn has_clipped_name(&self) -> bool {
        self.evidence.uncertainty.clipped
    }

    /// Returns independent limitations on the group’s name evidence.
    #[must_use]
    pub const fn name_uncertainty(&self) -> NameUncertainty {
        self.evidence.uncertainty
    }

    /// Includes exclusions and readable partial names, conservatively retaining unbounded candidates.
    #[must_use]
    pub fn may_contain(&self, id: CommodityId) -> bool {
        self.evidence.uncertainty.unbounded || self.evidence.candidates.contains(&id)
    }

    /// Lists resolved goods seen only on clipped cards with a legible name.
    pub fn partial_only(&self) -> impl Iterator<Item = CommodityId> + '_ {
        self.evidence.partial_only.iter().copied()
    }

    /// Returns rows ordered by first observation.
    #[must_use]
    pub fn rows(&self) -> &[CommodityRow<'a>] {
        &self.rows
    }

    /// Returns the geometric evidence for this group.
    #[must_use]
    pub const fn coverage(&self) -> &SectionCoverage {
        &self.coverage
    }
}

/// Joins the scans already assigned to one report group.
pub struct StitchingService {
    side: TradeSide,
}

impl StitchingService {
    /// Uses the resolved side of the report group.
    #[must_use]
    pub const fn new(side: TradeSide) -> Self {
        Self { side }
    }

    /// Groups complete card sources by resolved commodity.
    ///
    /// # Errors
    /// Refuses empty groups and repeated capture identities.
    pub fn stitch<'a>(&self, scans: &[Scan<'a>]) -> Result<StitchedScan<'a>, ScrollError> {
        self.group(scans, |assignment| {
            !matches!(assignment, Some(SectionAssignment::Excluded(_)))
        })
    }

    /// Groups only complete cards under local or demonstrably continuing headings.
    ///
    /// # Errors
    /// Refuses empty groups and repeated capture identities.
    pub fn stitch_preview<'a>(&self, scans: &[Scan<'a>]) -> Result<StitchedScan<'a>, ScrollError> {
        self.group(scans, |assignment| {
            assignment
                .and_then(SectionAssignment::row_section)
                .is_some()
        })
    }

    fn group<'a>(
        &self,
        scans: &[Scan<'a>],
        include: impl Fn(Option<SectionAssignment>) -> bool,
    ) -> Result<StitchedScan<'a>, ScrollError> {
        let mut ordered: Vec<_> = scans.iter().collect();
        sort_pages(&mut ordered, |scan| scan.page)?;
        let pages: Vec<_> = ordered.iter().map(|scan| (scan.page, scan.shop)).collect();
        let coverage = assign_sorted(self.side, &pages);
        let mut evidence = NameObservations::default();
        let mut rows = RowBuilder::default();
        let mut agreed_side = Some(self.side);
        for scan in ordered {
            evidence.record(scan, &coverage);
            if !coverage.side_conflict(scan.page.capture()) {
                rows.add(scan, &coverage, &include);
            } else {
                agreed_side = None;
            }
        }
        Ok(StitchedScan {
            agreed_side,
            coverage,
            rows: rows.rows,
            evidence,
        })
    }
}

/// Independent reasons to review the names in a group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NameUncertainty {
    /// A partial card has no usable name line.
    pub clipped: bool,
    /// A legible name requires a choice among bounded candidates.
    pub ambiguous: bool,
    /// A legible name could identify any commodity.
    pub unbounded: bool,
}

#[derive(Default, Debug)]
struct NameObservations {
    candidates: BTreeSet<CommodityId>,
    uncertainty: NameUncertainty,
    partial_only: BTreeSet<CommodityId>,
    complete: BTreeSet<CommodityId>,
}

impl NameObservations {
    fn record(&mut self, scan: &Scan<'_>, coverage: &SectionCoverage) {
        let cards = scan.shop.cards.iter().zip(scan.names).enumerate();
        for (index, (layout, original)) in cards {
            if matches!(
                layout,
                CardLayout::PartialCard {
                    name_for_gap: false
                }
            ) {
                self.uncertainty.clipped = true;
                continue;
            }
            let name = scan.name(index, original, coverage);
            self.uncertainty.ambiguous |=
                matches!(name, NameDecision::Ambiguous(ids) if !ids.is_empty());
            self.uncertainty.unbounded |= name.candidates().is_empty();
            self.candidates.extend(name.candidates().iter().copied());
            if let NameDecision::Unique(id) = name {
                if *layout == CardLayout::Complete {
                    self.complete.insert(*id);
                    self.partial_only.remove(id);
                } else if !self.complete.contains(id) {
                    self.partial_only.insert(*id);
                }
            }
        }
    }
}

#[derive(Default)]
struct RowBuilder<'a> {
    rows: Vec<CommodityRow<'a>>,
    by_good: BTreeMap<CommodityId, usize>,
}

impl<'a> RowBuilder<'a> {
    fn add(
        &mut self,
        scan: &Scan<'a>,
        coverage: &SectionCoverage,
        include: impl Fn(Option<SectionAssignment>) -> bool,
    ) {
        for &(source, original) in &scan.sources {
            if !include(coverage.assignment(source.capture(), source.card_index())) {
                continue;
            }
            let name = scan.name(source.card_index(), original, coverage);
            if let NameDecision::Unique(id) = name {
                let index = *self.by_good.entry(*id).or_insert(self.rows.len());
                if let Some(row) = self.rows.get_mut(index) {
                    row.sources.push(source);
                    continue;
                }
            }
            self.rows.push(CommodityRow {
                name,
                sources: vec![source],
            });
        }
    }
}
