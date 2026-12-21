// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only evidence from a local OCR Draft. None of these projections grant release authority.

use crate::api::PanelCopyStore;
use crate::api::model::{
    OcrDecision, OcrMergePlan, OcrMergePreview, OcrReview, PanelCopyFailure, PanelView,
    StagedEvidence,
};
use std::collections::BTreeMap;
use tallyline_capture::api::model::ImportedCapture;
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CardNumbers, CatalogueComparison, NameUncertainty, ScrollCoverage, ShopChoice, ShopPreviewRow,
    SourceGeometry,
};
use tallyline_reporting::api::model::{ImageHash, ReportId, ReportKey};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{
    CaptureId, CommodityId, PricePerScu, ScuQuantity, Timestamp,
};

/// An original card, independent of the current list order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrSource {
    /// Digest of the original encoded image.
    pub capture: CaptureId,
    /// Zero-based index in the full layout.
    pub card: usize,
}

/// A working field without any confirmation or confidence override.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrField<T> {
    /// Exact value, including explicit zero for stock.
    pub value: T,
    /// The chosen reading, absent for a typed correction.
    pub source: Option<OcrSource>,
}

/// Independent decisions for a resolved commodity.
#[derive(Debug, PartialEq, Eq)]
pub struct OcrChoices {
    /// Ordered sources for this row, including readings not chosen for any field.
    pub sources: Vec<OcrSource>,
    /// The working unit price, if entered or selected.
    pub price: Option<OcrField<PricePerScu>>,
    /// The working quantity, if entered or selected.
    pub stock: Option<OcrField<ScuQuantity>>,
    /// Explicit side-specific status, independent of SCU.
    pub status: Option<std::num::NonZeroU8>,
    /// Original card supplying the optional working size set.
    pub sizes: Option<OcrSource>,
}

/// Evidence for a complete card, including ignored and unselected readings.
#[derive(Debug, PartialEq)]
pub struct OcrCard {
    /// Original layout index, including any gaps.
    pub index: usize,
    /// Suggestions and their regions in the rectified shop.
    pub row: ShopPreviewRow,
    /// Name selection or exclusion.
    pub choice: ShopChoice,
    /// Every parsed numeric candidate, without raw text.
    pub numbers: CardNumbers,
}

/// Assignment at creation, independent of later game updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrVersion {
    /// No label was published for this target.
    Unknown,
    /// Bracketed by two observations of the same version.
    Certain(String),
    /// The capture followed the latest observation.
    Provisional(String),
    /// The observed label and any adjacent patch need a user decision.
    Uncertain(String, Option<String>),
}

/// Binds a source request to the exact pair shown in a saved report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrPanelKey {
    /// Selected report.
    pub report: ReportId,
    /// Capture contributing this page.
    pub capture: CaptureId,
    /// Digest of the expected masked file.
    pub digest: ImageHash,
}

impl OcrPanelKey {
    /// Takes the source identity from the displayed page.
    #[must_use]
    pub fn new(report: ReportId, page: &OcrPage) -> Self {
        Self {
            report,
            capture: page.image.origin().id,
            digest: page.digest,
        }
    }
}

/// A page with references to both redacted panels, never the source file.
#[derive(Debug)]
pub struct OcrPage {
    /// Original time, identity and confirmed assignment.
    pub image: ImportedCapture,
    /// Game version evidence for this capture.
    pub version: OcrVersion,
    /// Digest of the complete redacted pair.
    pub digest: ImageHash,
    /// Source-scale correction bound to the pair.
    pub geometry: SourceGeometry,
    /// Original cards in vertical order.
    pub cards: Vec<OcrCard>,
}

/// Group review at the time of saving.
#[derive(Debug, PartialEq, Eq)]
pub struct OcrFindings {
    /// Coverage of the track.
    pub scroll: ScrollCoverage,
    /// The track and all required sections were seen.
    pub full_coverage: bool,
    /// Visibility and ambiguity of the original names.
    pub names: NameUncertainty,
    /// Identities seen only on clipped cards.
    pub partial_only: Vec<CommodityId>,
    /// Multiple possible cards for the same commodity within a capture.
    pub repeated_cards: Vec<CommodityId>,
    /// Side-specific comparison against the then available catalogue.
    pub catalogue: CatalogueComparison,
}

impl OcrFindings {
    /// Summarises incomplete evidence without treating catalogue hints as geometric gaps.
    #[must_use]
    pub fn possibly_incomplete(&self) -> bool {
        !self.full_coverage
            || self.names != NameUncertainty::default()
            || !self.partial_only.is_empty()
            || matches!(&self.catalogue, CatalogueComparison::Compared { unobserved, .. } if !unobserved.is_empty())
    }
}

/// Identifies an unsaved worksheet without allocating a report number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomingPages;

/// Local inspection of saved evidence, separate from a manual report.
#[derive(Debug)]
pub struct OcrDraft<I = ReportId> {
    /// Identity of a saved report or an incoming worksheet.
    pub id: I,
    /// Chosen terminal, side and launcher channel.
    pub key: ReportKey,
    /// Persisted decisions bound to this revision.
    pub review: OcrReview,
    /// Oldest contributing capture.
    pub observed_at: CaptureInstant,
    /// State transition time for retention, independent of the observation.
    pub created_at: Timestamp,
    /// Original masked sources in scroll order.
    pub pages: Vec<OcrPage>,
    /// Group review findings.
    pub findings: OcrFindings,
    /// Only resolved and eligible rows have independent field choices.
    pub choices: BTreeMap<CommodityId, OcrChoices>,
}

/// A closed, path-free outcome for local Draft failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcrDraftError {
    /// A source has changed, left the queue or belongs to an existing report.
    Conflict,
    /// A staged pair could not be verified immediately before the handover.
    Evidence(PanelCopyFailure),
    /// Existing Drafts require a grouping decision.
    Grouping,
    /// Evidence is inconsistent or exceeds a storage limit.
    Invalid,
    /// Local storage could not confirm the operation.
    Unavailable,
}

/// Atomic handover of a checked worksheet from the capture queue to local review.
pub trait OcrDraftStore {
    /// Immutable snapshot of the matching reports and the proposed worksheet.
    type Grouping;

    /// Finds nearby open reports that need an explicit grouping decision.
    ///
    /// # Errors
    /// Refuses inconsistent sources, reports or assignments and failed reads.
    fn ocr_grouping(
        &mut self,
        staged: &StagedEvidence<'_>,
    ) -> Result<Option<Self::Grouping>, OcrDraftError>;

    /// Compares the exact incoming worksheet with a chosen nearby draft.
    ///
    /// # Errors
    /// Refuses a changed grouping, missing destination or incompatible evidence.
    fn preview_ocr_join(
        &mut self,
        staged: &StagedEvidence<'_>,
        grouping: &Self::Grouping,
        target: ReportId,
    ) -> Result<OcrMergePlan<IncomingPages>, OcrDraftError>;

    /// Transfers the reviewed queue pages directly to the chosen open draft.
    ///
    /// # Errors
    /// Refuses stale or incomplete choices, expired observations and unverifiable evidence.
    fn join_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        grouping: &Self::Grouping,
        plan: &OcrMergePlan<IncomingPages>,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<(), OcrDraftError>;

    /// Creates an independent Draft after the user chose to keep the reports separate.
    ///
    /// # Errors
    /// Requires the same worksheet, matching reports and evidence as the displayed decision.
    fn create_separate_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        copies: &impl PanelCopyStore,
        now: Timestamp,
        confirmed: &Self::Grouping,
    ) -> Result<ReportId, OcrDraftError>;

    /// Commits the entire set of staged sources, Draft and notification together.
    ///
    /// # Errors
    /// Rejects changed assignments, conflicting membership or unverifiable evidence.
    fn create_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        copies: &impl PanelCopyStore,
        now: Timestamp,
    ) -> Result<ReportId, OcrDraftError>;

    /// Compares the open revision and a second draft without opening image files.
    ///
    /// # Errors
    /// Refuses stale, incompatible, invalid or unavailable evidence.
    fn preview_ocr_merge(
        &mut self,
        shown: &OcrDraft,
        other: ReportId,
    ) -> Result<OcrMergePreview, OcrDraftError>;

    /// Moves both sets of original pages into the selected draft after explicit field decisions.
    ///
    /// # Errors
    /// Refuses unresolved, expired or changed drafts, missing panels and failed writes.
    fn merge_ocr(
        &mut self,
        plan: &OcrMergePlan,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<(), OcrDraftError>;

    /// Moves the later captures to a new local draft in one transaction.
    ///
    /// # Errors
    /// Refuses expired or changed drafts, missing panels, invalid cuts and failed writes.
    fn split_ocr(
        &mut self,
        shown: &OcrDraft,
        keep: usize,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<ReportId, OcrDraftError>;

    /// Loads both independent drafts from a single bounded snapshot.
    ///
    /// # Errors
    /// Refuses duplicate, missing, oversized or inconsistent drafts.
    fn open_ocr_pair(
        &mut self,
        current: ReportId,
        other: ReportId,
    ) -> Result<[OcrDraft; 2], OcrDraftError>;

    /// Opens saved evidence without re-reading or re-classifying the original image.
    ///
    /// # Errors
    /// Refuses a partial, malformed or unreadable set.
    fn open_ocr(&mut self, id: ReportId) -> Result<Option<OcrDraft>, OcrDraftError>;

    /// Checks one decision against the clock after obtaining the write reservation and reloading the draft.
    ///
    /// # Errors
    /// Refuses stale views, invalid decisions and failed reads or writes.
    fn apply_ocr_decision(
        &mut self,
        shown: &OcrDraft,
        decision: OcrDecision<'_>,
        clock: &impl Clock,
    ) -> Result<OcrDraft, OcrDraftError>;

    /// Rechecks the displayed binding before reading its masked file.
    ///
    /// # Errors
    /// Refuses a missing report, changed pair or unrelated capture.
    fn open_ocr_page(&mut self, key: OcrPanelKey) -> Result<OcrPage, OcrDraftError> {
        let draft = self.open_ocr(key.report)?.ok_or(OcrDraftError::Invalid)?;
        draft
            .pages
            .into_iter()
            .find(|page| OcrPanelKey::new(draft.id, page) == key)
            .ok_or(OcrDraftError::Invalid)
    }

    /// Lists only open OCR reports, most recently changed first.
    ///
    /// # Errors
    /// Rejects an invalid identity or failed read.
    fn ocr_drafts(&mut self) -> Result<Vec<ReportId>, OcrDraftError>;
}
