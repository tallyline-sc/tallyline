// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Raw readings, supplied-panel outcomes and local metadata session values.

pub use crate::anchor_evidence::{AnchorEvidence, LocateMiss, TextAnchor};
pub use crate::anchor_label::AnchorLabel;
pub use crate::anchor_labels::{AnchorLines, AnchorReadError};
pub use crate::anchor_search::{AnchorPass, AnchorRefusal, AnchorSettings, AnchorTile};
pub use crate::assortment::{Assortment, TerminalCandidate};
pub use crate::card_field::{CardField, FieldSource};
pub use crate::card_layout::{CaptureLayout, CardBorder, CardGeometry, CardLayout, ListViewport};
pub use crate::cargo_assessment::CargoAssessment;
pub use crate::cargo_boxes::CargoBoxes;
pub use crate::cargo_observation::{CargoFinding, CargoObservation};
pub use crate::catalogue_gaps::{CatalogueComparison, UnlistedCommodity};
pub use crate::commodity_name::{NameDecision, NameEvidence};
pub use crate::commodity_rows::{CommodityRow, NameUncertainty, Scan, ScanError, StitchedScan};
pub use crate::confidence::{Confidence, SendThreshold};
pub use crate::digit_evidence::{
    DigitEvidence, DigitShape, DigitThreshold, GlyphJudgement, InvalidDigitThreshold,
};
pub use crate::layout_evaluation::{
    CorpusCapture, EvaluationError, FieldCounts, FrozenBaseline, InvalidCounts, LayoutTheme,
    Measurement, MeasurementMode, ProfileKey, Verification,
};
pub use crate::layout_refusal::LayoutRefusal;
pub use crate::layout_versions::{LayoutVersions, VersionFinding, VersionReviewSession};
pub use crate::location_hints::LocationHints;
pub use crate::manual_panels::ManualPanels;
pub use crate::metadata_ownership_session::{
    LoopbackConnection, MetadataAttempt, MetadataGeneration, MetadataOwnership, MetadataRefusal,
    MetadataSessionState,
};
pub use crate::numeric_fields::{CardNumbers, FieldCandidate, FieldMatch, NumericBox};
pub use crate::numeric_profile::NumericProfile;
pub use crate::numeric_reading::{DecimalPrices, NumericReading};
pub use crate::panel_geometry::{
    GeometryProvenance, InvalidPanelLimits, PanelGeometry, PanelLimits, PanelRefusal,
    PreparedPanel, PreparedPanels, SourceGeometry, SuppliedPanels,
};
pub use crate::panel_proposal::PanelProposal;
pub use crate::panel_tone::PanelTone;
pub use crate::price_decision::{
    PriceBasis, PriceDecision, PriceMatch, PriceObservation, PriceProposal,
};
pub use crate::price_token::{PriceGeometry, PriceToken};
pub use crate::profile_match::{ProfileMatch, ProfileMiss};
pub use crate::profile_preview::{EstimatedPanels, ProfilePreview};
pub use crate::quantity_token::{QuantityBoundary, QuantityLayout, QuantityToken};
pub use crate::raw_transcription::{RawCard, RawField, RawTranscription};
pub use crate::reading_issue::ReadingIssue;
pub use crate::scroll_coverage::{
    OrderedCaptures, ScrollCoverage, ScrollError, ScrollGap, ScrollPage,
};
pub use crate::scroll_thumb::ScrollThumb;
pub use crate::section_coverage::{SectionAssignment, SectionCoverage, SectionReview};
pub use crate::shop_frame::{ShopSearch, TerminalSearch};
pub use crate::shop_header::{Expansion, Section, SectionHeader};
pub use crate::shop_preview::{ShopPreview, ShopPreviewRow};
pub use crate::shop_profile::{LocationProfile, ShopProfile, TerminalProfile};
pub use crate::shop_regions::{ShopField, ShopRegion};
pub use crate::shop_sections::{ShopLines, ShopReading, SideDecision};
pub use crate::shop_selection::{ShopChoice, ShopSelection};
pub use crate::stitching::{FieldDecision, StitchError, StitchedField};
pub use crate::tab_fill::TabFills;
pub use crate::terminal_resolver::{ShopTerminalRefusal, ShopTerminals, TerminalDecision};
pub use crate::terminal_settings::{InvalidTerminalSettings, TerminalResolutionSettings};
pub use crate::text_height::{GlyphSpan, TextSize};
pub use crate::tone_evidence::{ToneEvidence, ToneRegion};
pub use crate::tone_profile::{
    LowContrastCapture, StrokeClipping, ToneFindings, ToneLimits, ToneProfile,
};
pub use crate::working_scale::{TextRatios, WorkingScale};
pub use tallyline_reference_data::api::model::LocationEvidence;
