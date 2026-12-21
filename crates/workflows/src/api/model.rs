// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Application preferences shared across public boundaries.

pub use crate::capture_queue::{
    CaptureChoice, CaptureTimeCheck, CaptureTimeLimit, InvalidCaptureChoice, ShopContinuity,
    ShopSource,
};
pub use crate::cargo_review::{CargoContext, CargoPage, CargoProposals, CargoReviewError};
pub use crate::draft_evidence::{DraftEvidence, DraftPage, ShopValue};
pub use crate::group_review::GroupReview;
pub use crate::observed_commodity::{ObservedCard, ObservedCommodity};
pub use crate::ocr_decision::{OcrDecision, OcrEarlier, OcrReview};
pub use crate::ocr_draft::{
    IncomingPages, OcrCard, OcrChoices, OcrDraft, OcrDraftError, OcrField, OcrFindings, OcrPage,
    OcrPanelKey, OcrSource, OcrVersion,
};
pub use crate::ocr_merge_plan::OcrMergePlan;
pub use crate::ocr_merge_preview::{OcrDifference, OcrMergePreview, OcrSide};
pub use crate::ocr_page_order::{OcrPageOrder, OcrPagePosition};
pub use crate::ocr_price::{OcrApproval, OcrPrice, OcrStock};
pub use crate::ocr_reading::{OriginalReading, ReadingArea, ReadingCheck};
pub use crate::ocr_split::OcrPart;
pub use crate::ocr_version_choice::{OcrVersionApproval, OcrVersionChoice, OcrVersionState};
pub use crate::panel_copies::{PanelCopyFailure, PanelView, StagedEvidence};
pub use crate::panel_reserve::{PanelReserve, PanelSpace};
pub use crate::panel_usage::{PanelFootprint, PanelUsage};
pub use crate::selected_shop::{CheckedShop, SelectedShop};
pub use crate::shop_comparison::ShopComparison;
pub use crate::shop_worksheet::ShopWorksheet;
pub use crate::version_stamp_max_age::VersionStampMaxAge;
pub use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, Assortment, CardNumbers, CatalogueComparison, EstimatedPanels,
    FieldCandidate, FieldMatch, FieldSource, LayoutRefusal, LocateMiss, LocationHints,
    ManualPanels, NameDecision, NameUncertainty, NumericReading, PanelLimits, PanelProposal,
    PanelRefusal, PreparedPanels, PriceToken, ProfileMiss, QuantityBoundary, QuantityToken,
    ReadingIssue, ScrollCoverage, ScrollGap, ShopChoice, ShopField, ShopLines, ShopPreview,
    ShopPreviewRow, ShopRegion, ShopTerminalRefusal, ShopTerminals, SourceGeometry,
    TerminalCandidate, UnlistedCommodity,
};

/// A supported Tallyline colour theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Follow the operating system light or dark preference.
    #[default]
    System,
    /// Dark slate surfaces.
    Dark,
    /// Light surfaces.
    Light,
    /// High contrast surfaces.
    HighContrast,
}

impl Theme {
    /// Returns the stable settings and diagnostics value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
            Self::HighContrast => "high_contrast",
        }
    }
}

/// The desktop language preference, independent of the game's language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiLanguage {
    /// Use a supported system preference, falling back to British English.
    #[default]
    System,
    /// Use British English.
    English,
    /// Use German as spoken in Germany.
    German,
}

impl UiLanguage {
    /// Supported settings in display order.
    pub const ALL: [Self; 3] = [Self::System, Self::English, Self::German];

    /// Returns the saved language tag or the system preference selector.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::English => "en-GB",
            Self::German => "de-DE",
        }
    }
}

/// Application zoom relative to the operating system's display scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiScale {
    /// Four fifths of the original size.
    Percent80,
    /// Original size.
    #[default]
    Percent100,
    /// One and a quarter times the original size.
    Percent125,
    /// One and a half times the original size.
    Percent150,
    /// One and three quarters times the original size.
    Percent175,
    /// Twice the original size.
    Percent200,
}

impl UiScale {
    /// Supported settings in ascending display order.
    pub const ALL: [Self; 6] = [
        Self::Percent80,
        Self::Percent100,
        Self::Percent125,
        Self::Percent150,
        Self::Percent175,
        Self::Percent200,
    ];

    /// Returns the whole percentage used by the interface and stored preferences.
    #[must_use]
    pub const fn percent(self) -> u16 {
        match self {
            Self::Percent80 => 80,
            Self::Percent100 => 100,
            Self::Percent125 => 125,
            Self::Percent150 => 150,
            Self::Percent175 => 175,
            Self::Percent200 => 200,
        }
    }
}

/// The three display choices admitted in a local diagnostic preview.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DisplayPreferences {
    /// Saved colour theme.
    pub theme: Theme,
    /// Saved language selection before resolving the system preference.
    pub language: UiLanguage,
    /// Saved application zoom.
    pub scale: UiScale,
}

/// User-owned application preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppSettings {
    theme: Theme,
    ui_language: UiLanguage,
    ui_scale: UiScale,
    panel_reserve: PanelReserve,
    version_stamp_max_age: VersionStampMaxAge,
    stock_settings: tallyline_reporting::api::model::StockSettings,
    submission_mode: Option<tallyline_shared_kernel::api::model::SubmissionMode>,
    observation_age: tallyline_shared_kernel::api::model::ObservationAgeSettings,
    onboarding_complete: bool,
    update_checks: UpdateChecks,
    available_release: Option<ReleaseVersion>,
    dismissed_release: Option<ReleaseVersion>,
    last_update_attempt: Option<tallyline_shared_kernel::api::model::Timestamp>,
}

impl AppSettings {
    /// Reconstructs persisted application preferences.
    #[must_use]
    pub const fn from_persisted(theme: Theme, onboarding_complete: bool) -> Self {
        Self {
            theme,
            ui_language: UiLanguage::System,
            ui_scale: UiScale::Percent100,
            panel_reserve: PanelReserve::Mib64,
            version_stamp_max_age: VersionStampMaxAge::MAX,
            stock_settings: tallyline_reporting::api::model::StockSettings::baseline(),
            submission_mode: None,
            observation_age: tallyline_shared_kernel::api::model::ObservationAgeSettings::baseline(
            ),
            onboarding_complete,
            update_checks: UpdateChecks::Disabled,
            available_release: None,
            dismissed_release: None,
            last_update_attempt: None,
        }
    }

    /// Takes an immutable snapshot of the display choices alone.
    #[must_use]
    pub const fn display_preferences(&self) -> DisplayPreferences {
        DisplayPreferences {
            theme: self.theme,
            language: self.ui_language,
            scale: self.ui_scale,
        }
    }

    /// Returns whether the start screen has been acknowledged.
    #[must_use]
    pub const fn onboarding_complete(&self) -> bool {
        self.onboarding_complete
    }
    /// Returns the selected colour theme.
    #[must_use]
    pub const fn theme(&self) -> Theme {
        self.theme
    }

    /// Returns the saved language choice before system preference resolution.
    #[must_use]
    pub const fn ui_language(&self) -> UiLanguage {
        self.ui_language
    }

    /// Selects the desktop language without changing other preferences.
    #[must_use]
    pub const fn with_ui_language(mut self, language: UiLanguage) -> Self {
        self.ui_language = language;
        self
    }

    /// Returns the free space to leave after writing a masked panel pair.
    #[must_use]
    pub const fn panel_reserve(&self) -> PanelReserve {
        self.panel_reserve
    }

    /// Selects the free-space reserve without changing other preferences.
    #[must_use]
    pub const fn with_panel_reserve(mut self, reserve: PanelReserve) -> Self {
        self.panel_reserve = reserve;
        self
    }

    /// Returns the freshness policy for new imports.
    #[must_use]
    pub const fn version_stamp_max_age(&self) -> VersionStampMaxAge {
        self.version_stamp_max_age
    }

    /// Sets the version check interval independently of the report age limit.
    #[must_use]
    pub const fn with_version_stamp_max_age(mut self, age: VersionStampMaxAge) -> Self {
        self.version_stamp_max_age = age;
        self
    }

    /// Returns the selected application zoom.
    #[must_use]
    pub const fn ui_scale(&self) -> UiScale {
        self.ui_scale
    }

    /// Restores a validated zoom level without changing other preferences.
    #[must_use]
    pub const fn with_ui_scale(mut self, scale: UiScale) -> Self {
        self.ui_scale = scale;
        self
    }
}

/// Permission to check the public release endpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateChecks {
    /// No release requests are made.
    #[default]
    Disabled,
    /// At most one release request per 24 hours.
    Enabled,
}

impl AppSettings {
    /// Returns the persisted release-check permission.
    #[must_use]
    pub const fn update_checks(&self) -> UpdateChecks {
        self.update_checks
    }

    /// Returns the last reserved release request time, including failed requests.
    #[must_use]
    pub const fn last_update_attempt(
        &self,
    ) -> Option<tallyline_shared_kernel::api::model::Timestamp> {
        self.last_update_attempt
    }

    /// Reconstructs release-check preferences without changing other settings.
    #[must_use]
    pub const fn with_update_state(
        mut self,
        checks: UpdateChecks,
        attempt: Option<tallyline_shared_kernel::api::model::Timestamp>,
    ) -> Self {
        self.update_checks = checks;
        self.last_update_attempt = attempt;
        self
    }
}

pub use crate::scan_versions::{GroupVersion, ScanVersion, ScanVersions, VersionComparison};
pub use crate::tone_notices::{QueueTone, ToneNotice, ToneSource};
pub use tallyline_shared_kernel::api::model::ReleaseVersion;

/// The passive result of a release check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    /// No check has completed in this session.
    #[default]
    NotChecked,
    /// The installed version is at least the latest standard release.
    Current,
    /// A newer standard release has an actionable release page.
    Available(ReleaseVersion),
    /// The known available release was explicitly dismissed.
    Dismissed,
    /// No answer could be validated; core work remains available.
    Unavailable,
}

/// A release request could not be completed or validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateFailure;

impl AppSettings {
    /// Returns the last validated available release.
    #[must_use]
    pub const fn available_release(&self) -> Option<ReleaseVersion> {
        self.available_release
    }

    /// Returns the release whose notice was explicitly dismissed.
    #[must_use]
    pub const fn dismissed_release(&self) -> Option<ReleaseVersion> {
        self.dismissed_release
    }

    /// Restores only validated release identities and their dismissal choice.
    #[must_use]
    pub const fn with_release_notice(
        mut self,
        available: Option<ReleaseVersion>,
        dismissed: Option<ReleaseVersion>,
    ) -> Self {
        self.available_release = available;
        self.dismissed_release = dismissed;
        self
    }

    /// Restores passive notice state against the immutable installed version.
    #[must_use]
    pub fn cached_update(&self, installed: ReleaseVersion) -> UpdateStatus {
        if self.update_checks == UpdateChecks::Disabled {
            return UpdateStatus::NotChecked;
        }
        match self.available_release {
            Some(version) if version <= installed => UpdateStatus::Current,
            Some(version) if self.dismissed_release == Some(version) => UpdateStatus::Dismissed,
            Some(version) => UpdateStatus::Available(version),
            None => UpdateStatus::NotChecked,
        }
    }
}

impl AppSettings {
    /// Retains a validated available notice when a later check is unavailable.
    #[must_use]
    pub fn resolve_update(&self, installed: ReleaseVersion, result: UpdateStatus) -> UpdateStatus {
        match self.cached_update(installed) {
            UpdateStatus::NotChecked => result,
            cached @ (UpdateStatus::Available(_)
            | UpdateStatus::Dismissed
            | UpdateStatus::Current
            | UpdateStatus::Unavailable) => cached,
        }
    }
}

impl AppSettings {
    /// Returns independently validated SCU review bands.
    #[must_use]
    pub const fn stock_settings(&self) -> tallyline_reporting::api::model::StockSettings {
        self.stock_settings
    }
    /// Reconstructs preferences with validated SCU review bands.
    #[must_use]
    pub const fn with_stock_settings(
        mut self,
        settings: tallyline_reporting::api::model::StockSettings,
    ) -> Self {
        self.stock_settings = settings;
        self
    }
}

impl AppSettings {
    /// Returns the explicit global mode, or absence for the caller's checked build default.
    #[must_use]
    pub const fn submission_mode_override(
        &self,
    ) -> Option<tallyline_shared_kernel::api::model::SubmissionMode> {
        self.submission_mode
    }
    /// Resolves the explicit preference against a build/onboarding default supplied by the app.
    #[must_use]
    pub const fn submission_mode(
        &self,
        fallback: tallyline_shared_kernel::api::model::SubmissionMode,
    ) -> tallyline_shared_kernel::api::model::SubmissionMode {
        match self.submission_mode {
            Some(mode) => mode,
            None => fallback,
        }
    }
    /// Returns the validated tighten-only observation-age and confirmation lifetime.
    #[must_use]
    pub const fn observation_age(
        &self,
    ) -> tallyline_shared_kernel::api::model::ObservationAgeSettings {
        self.observation_age
    }
    /// Selects a global mode for future releases without changing already queued snapshots.
    #[must_use]
    pub fn with_submission_mode(
        mut self,
        mode: Option<tallyline_shared_kernel::api::model::SubmissionMode>,
    ) -> Self {
        self.submission_mode = mode;
        self
    }
    /// Replaces the observation-age limit with an independently validated tightening.
    #[must_use]
    pub fn with_observation_age(
        mut self,
        age: tallyline_shared_kernel::api::model::ObservationAgeSettings,
    ) -> Self {
        self.observation_age = age;
        self
    }
}
impl AppSettings {
    pub(crate) fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    pub(crate) fn with_completed_onboarding(mut self) -> Self {
        self.onboarding_complete = true;
        self
    }
}
