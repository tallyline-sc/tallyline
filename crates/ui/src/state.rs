// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owned shell state and worker result handling.

use crate::api::DialogPresenter;
use crate::api::model::{
    FolderAccess, FolderEstimate, FolderFailure, FolderTicket, ImportIssue, ImportSummary,
    RetryResult,
};
use crate::background_failure::BackgroundFailure;
use crate::folder_preview::imports::Imports;
use crate::folder_preview::management::FolderList;
use crate::game_witness::GameWitnessView;
use std::collections::BTreeMap;
use tallyline_capture::api::model::WatchedFolder;
use tallyline_game::api::model::{EnvironmentMapping, WitnessMode};
use tallyline_workflows::api::model::{
    AppSettings, PanelCopyFailure, PanelReserve, PanelSpace, PanelUsage, Theme, ToneNotice,
    ToneSource, UiLanguage, UiScale, VersionStampMaxAge,
};

/// A primary shell view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// First-launch legal and setup entry screen.
    #[default]
    Onboarding,
    /// The main workspace and its empty capture state.
    Home,
    /// Cached environment-specific terminal and commodity browsing.
    Reference,
    /// Persistent keyboard-driven manual Report entry.
    Manual,
    /// Durable fixed-mode submission history and explicit unsent cancellation.
    Queue,
    /// Application preferences.
    Settings,
    /// Local support preview and explicit UEX connection test.
    Diagnostics,
}

/// Failure to confirm one explicit decision on a queued image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureChoiceError {
    /// The chosen time exceeds the current time. No write was attempted.
    Future,
    /// The chosen time exceeds the release window and has not been saved.
    Expired,
    /// The stored queue entry did not match the choice. No change was committed.
    Changed,
    /// The worker could not confirm the stored decision.
    Unconfirmed,
}

/// A worker result that never requests a dialog or window command.
#[derive(Debug)]
pub enum BackgroundEvent {
    /// One admitted screenshot with its frozen folder evidence.
    CaptureImported(tallyline_capture::api::model::ImportedCapture),
    /// Unconfirmed response to a local queue inspection.
    CaptureReviewed {
        /// Session-local operation identity.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Local outlines, a masked preview or a path-free refusal.
        result: Result<crate::api::model::CaptureReview, crate::api::model::CaptureReviewFailure>,
    },
    /// Outcome of a channel or time decision on one queued image.
    CaptureAssignment {
        /// Session-local identity of the write.
        ticket: u64,
        /// The queue applies a decision only after a confirmed commit.
        outcome: Result<(), CaptureChoiceError>,
    },
    /// One explicitly requested register lookup.
    RefusalReviewed {
        /// Identifies the current local review.
        ticket: FolderTicket,
        /// Metadata without any decoded image.
        result: RetryResult,
    },
    /// The desktop worker can receive confirmed folders.
    FolderImportAvailable,
    /// The desktop could not start this batch.
    FolderImportRefused,
    /// Final counts and path-free issues for one manual folder scan.
    FolderScanned(ImportSummary),
    /// Counts of files still set aside when the writer opened the database.
    ImportHistory(BTreeMap<ImportIssue, u64>),
    /// A version observation conflicted with the last committed pair.
    GameVersionsRejected,
    /// A committed game-version fetch with its observation time.
    GameVersionsObserved(tallyline_reference_data::api::model::ReferenceDataRefreshed),
    /// Complete queue snapshot of repeated tone findings in source order.
    CaptureToneNotices(Vec<(ToneSource, ToneNotice)>),
    /// Outcome of one folder metadata estimate.
    FolderPreviewed {
        /// Identity of the form request.
        ticket: FolderTicket,
        /// Path-free outcome for the selected folder.
        result: Result<FolderEstimate, FolderFailure>,
    },
    /// Local proposal returned after explicit confirmation of a preview.
    FolderConfirmed {
        /// Identity of the preview the user confirmed.
        ticket: FolderTicket,
        /// The private folder settings or a path-free error.
        result: Result<WatchedFolder, FolderFailure>,
    },
    /// Last directory access result for a single session folder.
    FolderChecked {
        /// Identity of the explicit check.
        ticket: FolderTicket,
        /// Closed, path-free outcome.
        access: FolderAccess,
    },
    /// Local reserve status without drive measurements.
    PanelSpaceChecked {
        /// The setting used for this check.
        reserve: PanelReserve,
        /// Encoded size of the blocked write, or zero for a reserve-only check.
        write_bytes: u64,
        /// Free space relative to the reserve.
        space: PanelSpace,
    },
    /// Local totals for the requested working-copy check.
    PanelUsageChecked(Result<PanelUsage, PanelCopyFailure>),
    /// Result of one public UEX check without raw response text.
    ConnectionTested {
        /// Closed transport outcome or bounded response summary.
        result: tallyline_reference_data::api::model::ConnectionResult,
        /// Worker observation time, independent of reference freshness.
        observed_at: tallyline_shared_kernel::api::model::Timestamp,
    },
    /// Result of a single explicitly confirmed file export.
    DiagnosticsSaved(Result<(), tallyline_workflows::api::DiagnosticExportFailure>),
    /// Closed result for an explicitly requested local diagnostic preview.
    DiagnosticsPrepared(
        Result<
            tallyline_workflows::api::DiagnosticPreview,
            tallyline_workflows::api::DiagnosticExportFailure,
        >,
    ),
    /// Committed queue state and passive feedback from the session owner.
    SubmissionUpdated(Box<crate::api::model::SubmissionUpdate>),
    /// Unconfirmed suggestions for the current masked selector.
    LocationChecked {
        /// Session-local request identity.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Candidate identities only.
        hints: tallyline_workflows::api::model::LocationHints,
    },
    /// Unconfirmed shop readings for a corrected queue image.
    ShopChecked {
        /// Session-local request identity.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Candidate rows and section evidence, or `None` if the reader failed.
        rows: Option<tallyline_workflows::api::model::ShopPreview>,
    },
    /// Local assortment comparison for the current pair of readings.
    ShopTerminalsChecked {
        /// Identity of the reading that completed the pair.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Every candidate with its evidence, or the reason for abstention.
        result: Result<
            std::sync::Arc<tallyline_workflows::api::model::CheckedShop>,
            tallyline_workflows::api::model::ShopTerminalRefusal,
        >,
    },
    /// Local readings for the selected shop images.
    ShopGroupChecked {
        /// Ties the result to one request and its unchanged choices.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Localised at display time, absent when the readings cannot be grouped.
        result: Option<Box<crate::group_review::QueueReview>>,
    },
    /// Masked pixels or a refusal for one explicit inspection.
    PanelsInspected {
        /// Session-local request identity.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Display only, without an attachment binding.
        result: crate::panel_inspection::InspectionResult,
    },
    /// Source-scale selected region delivered only for the exact current Report version.
    AttachmentPreview {
        /// Stable Report identity.
        id: tallyline_reporting::api::model::ReportId,
        /// Saved Draft when preparation changed its binding.
        saved: Option<Box<tallyline_reporting::api::model::Report>>,
        /// Version shown when the selection was requested.
        expected: u64,
        /// Private region only, with its source binding and observation time.
        preview: tallyline_workflows::api::ManualAttachmentPreview,
    },
    /// Current account evidence and the attachment-related part of release readiness.
    AttachmentStatus {
        /// Stable Report identity.
        id: tallyline_reporting::api::model::ReportId,
        /// Current version checked by the worker.
        expected: u64,
        /// Accepted account snapshot used for this policy lookup.
        account: tallyline_submission::api::model::AccountState,
        /// Dated account policy, or an actionable storage failure.
        policy: Result<
            tallyline_submission::api::model::ScreenshotPolicy,
            tallyline_submission::api::model::StorageFailure,
        >,
        /// Attachment-only verdict, without claiming complete release readiness.
        readiness: Result<(), tallyline_workflows::api::ManualAttachmentBlock>,
    },
    /// A private attachment operation failed without changing the view or focus.
    AttachmentFailed {
        /// Stable Report identity.
        id: tallyline_reporting::api::model::ReportId,
        /// Version requested by the user action.
        expected: u64,
        /// Closed actionable failure with no path or pixels.
        failure: tallyline_workflows::api::ManualAttachmentFailure,
    },

    /// A passive credential result with no secret values.
    CredentialsUpdated {
        /// The last accepted account.
        account: tallyline_submission::api::model::AccountState,
        /// A closed failure that does not replace the accepted identity.
        failure: Option<tallyline_submission::api::model::CredentialFailure>,
        /// Whether read-only packaged installation data is usable.
        available_token: bool,
        /// Whether an independently checked Linux fallback can be offered after warning.
        fallback_available: bool,
    },
    /// Historical non-JSON metadata, without changing current cache or window state.
    ReferenceDiagnostic(crate::api::model::ReferenceDiagnostic),
    /// Local save result, independent of navigation since the request.
    OcrSaved {
        /// Unique attempt from the displayed preview.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Committed identity, matching reports or a local refusal.
        result:
            Result<crate::ocr_save::OcrSaveOutcome, tallyline_workflows::api::model::OcrDraftError>,
    },
    /// Local OCR identities, independent of the manual editor.
    OcrDraftsLoaded(
        Result<
            Vec<tallyline_reporting::api::model::ReportId>,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    ),
    /// Outcome of a local merge of two checked drafts.
    OcrCombined {
        /// Correlation with the pending merge.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Commit acknowledgement or a path-free refusal.
        result: Result<(), tallyline_workflows::api::model::OcrDraftError>,
    },
    /// Outcome of a confirmed local split.
    OcrSplit {
        /// Correlation with the pending split.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// New local identifier or a path-free refusal.
        result: Result<
            tallyline_reporting::api::model::ReportId,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// Joint scrollbar evidence for a checked pair of drafts.
    OcrPagesOrdered {
        /// Correlation with the open comparison.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Combined order or a path-free refusal.
        result: Result<
            tallyline_workflows::api::model::OcrPageOrder,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// Differences between the two selected saved drafts.
    OcrMergeCompared {
        /// Correlation with the selected pair.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Working field differences or a path-free refusal.
        result: Result<
            tallyline_workflows::api::model::OcrMergePreview,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// One explicitly requested, read-only snapshot of saved OCR fields.
    OcrOpened {
        /// Worker clock for the initial age assessment.
        checked: tallyline_shared_kernel::api::model::Timestamp,
        /// Correlation with the current inspection.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Checked local evidence or a path-free failure.
        result: Result<
            Box<tallyline_workflows::api::model::OcrDraft>,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// Completion of one explicit local decision.
    OcrDecisionSaved {
        /// Correlation with the displayed revision.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Worker clock at the transaction.
        checked: tallyline_shared_kernel::api::model::Timestamp,
        /// Reopened evidence or a path-free failure.
        result: Result<
            Box<tallyline_workflows::api::model::OcrDraft>,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// A time limit or the applicable age policy changed.
    OcrAgeChecked {
        /// Correlation with the last open or decision.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// New worker clock reading.
        checked: tallyline_shared_kernel::api::model::Timestamp,
    },
    /// Local comparison of saved OCR decisions.
    OcrCompared {
        /// Selection, review policy and reference revision for this request.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Checked results, absent if the worker could not perform the comparison.
        result: Option<crate::ocr_comparison::OcrResults>,
    },
    /// A separately requested source with no original path or submission authority.
    OcrPanelsOpened {
        /// Selection at the time of the request.
        request: crate::ocr_panels::OcrPanelRequest,
        /// Checked masked panels or a local failure.
        result: Result<
            Box<tallyline_workflows::api::model::PanelView>,
            tallyline_workflows::api::model::OcrDraftError,
        >,
    },
    /// Durable manual Drafts loaded after storage commits without changing focus or view.
    ReportsLoaded {
        /// Most recently edited Drafts first.
        reports: Vec<tallyline_reporting::api::model::Report>,
        /// Draft explicitly created or edited by this user action.
        selected: Option<tallyline_reporting::api::model::ReportId>,
    },
    /// The committed result or refusal for exactly one manual edit attempt.
    ReportEditFinished {
        /// Editor-owned unique attempt.
        request: crate::api::model::ManualEditRequestId,
        /// Requested Draft identity.
        id: tallyline_reporting::api::model::ReportId,
        /// Draft version observed when the request was admitted.
        expected: u64,
        /// Saved state or actionable refusal, without replacing unrelated input.
        result: Result<
            Box<tallyline_reporting::api::model::Report>,
            tallyline_reporting::api::RepositoryError,
        >,
    },
    /// Committed assessments for one request, without selecting a Draft or moving focus.
    ReportReviewed {
        /// Draft version used when this request was queued.
        expected: u64,
        /// The saved Report and exact assessments.
        review: Box<tallyline_reporting::api::model::ManualReview>,
        /// Reference snapshot used for these assessments.
        snapshot: tallyline_reference_data::api::model::ReferenceSnapshot,
    },
    /// A request-bound numerical review failure.
    ReviewFailed {
        /// Requested Draft identity.
        id: tallyline_reporting::api::model::ReportId,
        /// Draft version used by the request.
        expected: u64,
        /// Actionable refusal without replacing input.
        error: tallyline_reporting::api::RepositoryError,
    },
    /// A manual Report operation failed without losing the displayed input.
    ReportFailed(tallyline_reporting::api::RepositoryError),
    /// A passive refresh starts without replacing cached records.
    ReferenceRefreshStarted,
    /// Environment-specific cache state and its injected clock observation.
    ReferenceUpdated {
        /// LIVE records.
        live: tallyline_reference_data::api::model::ReferenceSnapshot,
        /// PTU records with no borrowed LIVE priors.
        ptu: tallyline_reference_data::api::model::ReferenceSnapshot,
        /// The worker clock when these snapshots were published.
        observed_at: tallyline_shared_kernel::api::model::Timestamp,
    },
    /// Passive release metadata result with no window command.
    UpdateChecked(tallyline_workflows::api::model::UpdateStatus),
    /// Local witness settings and sanitised facts from the file worker.
    GameWitnessLoaded(GameWitnessView),
    /// An actionable failure that stays visible across view changes.
    Failure(BackgroundFailure),
    /// The local settings worker has stopped and cannot confirm outstanding writes.
    SettingsStopped(BackgroundFailure),
    /// Preferences loaded or successfully committed by the file worker.
    SettingsLoaded(AppSettings),
    /// The validated offline catalogue, without requesting a dialog.
    LicencesLoaded(crate::api::model::LicenceCatalogue),
    /// The bundled catalogue is missing, unreadable or incomplete.
    LicencesUnavailable,
}

#[derive(Default)]
enum SettingsWorker {
    #[default]
    Starting,
    Ready,
    Stopped(BackgroundFailure),
}

/// Owned shell state shared by drawn and windowless tests.
#[derive(Default)]
pub struct ShellState {
    pub(crate) last_import: Option<ImportSummary>,
    pub(crate) import_history: BTreeMap<ImportIssue, u64>,
    pub(crate) captures: crate::shell_content::CapturePanel,
    pub(crate) focused_imports: Option<egui::Id>,
    pub(crate) recovery: crate::capture_recovery::Recovery,
    pub(crate) comparison: crate::shop_comparison::Comparison,
    pub(crate) ocr: crate::ocr_browser::OcrBrowser,
    pub(crate) ocr_save: crate::ocr_save::SaveState,
    pub(crate) tone: crate::shell_content::TonePanel,
    pub(crate) submission: crate::submission_controls::SubmissionControlState,
    credentials: crate::credentials::CredentialSetup,
    pub(crate) folder_preview: crate::folder_preview::FolderForm,
    pub(crate) folder_list: FolderList,
    pub(crate) panel_space: crate::panel_space::SpaceCheck,
    pub(crate) panel_check: crate::panel_check::PanelCheck,
    pub(crate) connection_test: crate::connection_test::ConnectionTest,
    pub(crate) diagnostics: crate::diagnostics::Diagnostics,
    pub(crate) stock_settings_editor: crate::stock_settings::StockSettingsEditor,
    pub(crate) version_stamp_editor: crate::version_stamp_settings::Editor,
    view: View,
    manual: crate::manual_editor::ManualEditor,
    references: crate::reference_browser::ReferenceBrowser,
    notice: Option<BackgroundFailure>,
    storage_warning: Option<BackgroundFailure>,
    reference_notice: Option<BackgroundFailure>,
    dialogs: DialogPresenter,
    settings: AppSettings,
    pub(crate) language_focus: Option<UiLanguage>,
    pub(crate) pending_scale: Option<UiScale>,
    busy: bool,
    worker: SettingsWorker,
    game_witness: GameWitnessView,
    mapping_loaded: bool,
    game_channel_draft: String,
    update_status: tallyline_workflows::api::model::UpdateStatus,
}

impl ShellState {
    pub(crate) fn channel_mapping_loaded(&self) -> bool {
        self.ready() && self.mapping_loaded
    }

    pub(crate) fn folder_list_with_mapping(
        &mut self,
    ) -> (&mut FolderList, Option<&EnvironmentMapping>) {
        let mapping = self
            .channel_mapping_loaded()
            .then_some(&self.game_witness.settings.environment_mapping);
        (&mut self.folder_list, mapping)
    }

    pub(crate) fn show_captures(
        &mut self,
        ui: &mut egui::Ui,
        catalogue: &crate::api::Catalogue,
        theme: tallyline_egui::Theme,
    ) {
        use crate::catalogue::Message;
        let mapping = match self.worker {
            SettingsWorker::Stopped(_) => Err(Message::QueueCaptureChoiceExhausted),
            SettingsWorker::Ready if self.channel_mapping_loaded() && !self.busy => {
                Ok(&self.game_witness.settings.environment_mapping)
            }
            SettingsWorker::Starting | SettingsWorker::Ready => Err(Message::QueueCaptureSettings),
        };
        let available = self.ready();
        let selected = self.captures.selected();
        self.captures.show(ui, catalogue, theme, mapping);
        if self.captures.selected() != selected {
            self.recovery = Default::default();
        } else if let Some(target) = selected {
            if !available {
                crate::attachment_controls::status(ui, catalogue, Message::QueueCaptureUnavailable);
                return;
            }
            let context = crate::panel_reading::PanelContext::for_capture(self, target);
            ui.push_id(("queue-review", target.id), |ui| {
                self.recovery.show(
                    ui,
                    catalogue,
                    target,
                    context,
                    &mut self.manual.inspector.sequence,
                );
            });
        }
        self.show_comparison(ui, catalogue, theme);
    }

    /// Returns the user-editable local channel selection.
    pub fn game_channel_draft(&mut self) -> &mut String {
        &mut self.game_channel_draft
    }
    /// Returns the last durable local witness observation.
    #[must_use]
    pub const fn game_witness(&self) -> &GameWitnessView {
        &self.game_witness
    }

    /// Returns whether the settings worker is available for writes.
    #[must_use]
    pub const fn ready(&self) -> bool {
        matches!(self.worker, SettingsWorker::Ready)
    }

    /// Opens About in direct response to a user action.
    pub fn open_about(&mut self) {
        self.dialogs.open_about();
    }

    /// Draws dialogs owned by the presenter.
    pub fn show_dialogs(
        &mut self,
        context: &egui::Context,
        catalogue: &crate::api::Catalogue,
        unit: &crate::api::FanKitUnit,
    ) {
        let theme = crate::api::resolve_theme(self.settings.theme(), context.system_theme());
        self.dialogs.show(context, catalogue, unit, theme);
    }
    /// Returns the preferences confirmed by the settings worker.
    #[must_use]
    pub const fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Returns whether a settings update is waiting for its worker.
    #[must_use]
    pub const fn busy(&self) -> bool {
        self.busy
    }

    /// Converts a direct user action into a bounded worker command.
    pub fn act(&mut self, action: UserAction) -> Option<SettingsCommand> {
        if self.busy
            || !self.ready()
            || (matches!(action, UserAction::ChoosePanelReserve(_)) && self.ocr_save.pending())
        {
            return None;
        }
        self.busy = true;
        Some(match action {
            UserAction::ChangeSubmissionMode(mode) => SettingsCommand::ChangeSubmissionMode(mode),
            UserAction::ChangeObservationAge(age) => SettingsCommand::ChangeObservationAge(age),
            UserAction::ChangeEnvironmentMapping(channel, environment) => {
                SettingsCommand::ChangeEnvironmentMapping(channel, environment)
            }
            UserAction::DismissUpdate => SettingsCommand::DismissUpdate,
            UserAction::ChangeUpdateChecks(checks) => SettingsCommand::ChangeUpdateChecks(checks),
            UserAction::ChangeStockSettings(settings) => {
                SettingsCommand::ChangeStockSettings(settings)
            }
            UserAction::ChooseLanguage(language) => SettingsCommand::ChangeUiLanguage(language),
            UserAction::ChooseUiScale(scale) => SettingsCommand::ChangeUiScale(scale),
            UserAction::ChoosePanelReserve(reserve) => SettingsCommand::ChangePanelReserve(reserve),
            UserAction::ChangeVersionStampMaxAge(age) => {
                SettingsCommand::ChangeVersionStampMaxAge(age)
            }
            UserAction::ChooseTheme(theme) => SettingsCommand::ChangeTheme(theme),
            UserAction::ChooseGameChannel(channel) => SettingsCommand::ChangeGameChannel(channel),
            UserAction::RefreshWitness => SettingsCommand::RefreshWitness,
            UserAction::ChangeWitnessMode(mode) => SettingsCommand::ChangeWitnessMode(mode),
            UserAction::ContinueOnboarding => SettingsCommand::CompleteOnboarding,
        })
    }
    /// Applies a worker result without changing the view or window state.
    pub fn receive(&mut self, event: BackgroundEvent) {
        match event {
            BackgroundEvent::RefusalReviewed { ticket, result } => {
                self.folder_list.review.receive(&ticket, result)
            }
            BackgroundEvent::FolderImportAvailable => {
                if matches!(self.folder_list.imports, Imports::Unavailable) && self.ready() {
                    self.folder_list.imports = Imports::Ready;
                }
            }
            BackgroundEvent::FolderImportRefused => {
                if self.folder_list.imports.busy() {
                    self.folder_list.imports = Imports::Refused;
                }
            }
            BackgroundEvent::FolderScanned(summary) => {
                self.folder_list.review.close();
                self.folder_list.imports.finish();
                self.last_import = Some(summary);
            }
            BackgroundEvent::ImportHistory(counts) => self.import_history = counts,
            BackgroundEvent::CaptureImported(image) => self.captures.admit(image),
            BackgroundEvent::CaptureAssignment { ticket, outcome } => {
                self.captures.assignment_finished(ticket, outcome);
            }
            BackgroundEvent::CaptureReviewed { ticket, result } => {
                self.recovery.receive(ticket, result)
            }
            BackgroundEvent::GameVersionsRejected => self.captures.reject_observation(),
            BackgroundEvent::GameVersionsObserved(refresh) => self.captures.observe(&refresh),
            BackgroundEvent::CaptureToneNotices(notices) => self.tone.receive(notices),
            BackgroundEvent::FolderPreviewed { ticket, result } => {
                self.folder_preview.receive(&ticket, result)
            }
            BackgroundEvent::FolderConfirmed { ticket, result } => {
                self.folder_preview
                    .confirmed(&ticket, result, &mut self.folder_list);
            }
            BackgroundEvent::FolderChecked { ticket, access } => {
                self.folder_list.checks.receive(&ticket, access);
            }
            BackgroundEvent::PanelSpaceChecked {
                reserve,
                write_bytes,
                space,
            } => {
                if self.ready() && self.settings.panel_reserve() == reserve {
                    self.panel_space.receive(write_bytes, space);
                }
            }
            BackgroundEvent::PanelUsageChecked(result) => self.panel_check.receive(result),
            BackgroundEvent::ConnectionTested {
                result,
                observed_at,
            } => {
                self.connection_test.receive(result, observed_at);
            }
            BackgroundEvent::DiagnosticsPrepared(result) => self.diagnostics.receive(result),
            BackgroundEvent::DiagnosticsSaved(result) => self.diagnostics.saved(result),
            BackgroundEvent::SubmissionUpdated(mut update) => {
                self.submission.background_feedback = update.background_feedback;
                self.submission.queue.received(update.jobs);
                self.submission
                    .queue
                    .received_copy_sources(update.copy_sources);
                self.submission.discard_revoked_copy();
                self.submission
                    .queue
                    .received_withdrawals(update.withdrawals);
                self.submission
                    .queue
                    .received_client_version(update.client_version);
                self.submission
                    .queue
                    .received_service_fences(update.service_fences);
                self.submission
                    .queue
                    .received_authenticated_quotas(update.authenticated_quotas);
                self.submission.queue.received_waiting(update.waiting);
                self.submission
                    .queue
                    .received_schedule_time(update.assessed_at);
                self.submission
                    .accounts
                    .refresh(self.credentials.account(), self.submission.queue.jobs());
                self.submission
                    .queue
                    .received_lifecycle_busy(update.lifecycle_busy);
                self.submission.queue.received_lifecycle_account(update.lifecycle_account.filter(|name| matches!(self.credentials.account(), tallyline_submission::api::model::AccountState::Validated { username, .. } if username == name)));
                for ledger in update.lifecycles {
                    self.submission.queue.received_lifecycle(ledger);
                }
                for mapping in update.mappings {
                    self.submission.queue.received_mapping(mapping);
                }
                if update.completed {
                    self.manual.busy = false;
                    self.submission.complete(&mut update.feedback);
                }
                if update.completed || update.feedback.is_some() {
                    self.submission.feedback = update.feedback;
                }
                self.receive(BackgroundEvent::ReportsLoaded {
                    reports: update.reports,
                    selected: None,
                });
            }
            BackgroundEvent::LocationChecked { ticket, hints } => {
                if let Some(form) = &mut self.recovery.form
                    && form.readings.location.waiting_for(ticket)
                {
                    form.readings.location.receive(ticket, hints);
                    form.readings.terminals.prepare(ticket);
                } else if let Some(form) = &mut self.manual.inspector.form {
                    form.readings.location.receive(ticket, hints);
                }
            }
            BackgroundEvent::ShopChecked { ticket, rows } => self.receive_shop(ticket, rows),
            BackgroundEvent::ShopTerminalsChecked { ticket, result } => {
                if let Some(form) = &mut self.recovery.form {
                    form.readings.terminals.receive(ticket, result);
                }
            }
            BackgroundEvent::ShopGroupChecked { ticket, result } => {
                self.receive_shop_group(ticket, result);
            }
            BackgroundEvent::PanelsInspected { ticket, result } => {
                self.manual.inspector.receive(ticket, result)
            }
            BackgroundEvent::AttachmentPreview {
                id,
                expected,
                saved,
                preview,
            } => {
                let version = if let Some(report) = saved {
                    let version = report.version();
                    self.receive_drafts(vec![*report], None);
                    version
                } else {
                    expected
                };
                self.manual.preview_received(id, version, preview);
            }
            BackgroundEvent::AttachmentStatus {
                id,
                expected,
                account,
                policy,
                readiness,
            } => self
                .manual
                .attachment_status(id, expected, account, policy, readiness),
            BackgroundEvent::AttachmentFailed {
                id,
                expected,
                failure,
            } => self.manual.attachment_failed(id, expected, failure),

            BackgroundEvent::Failure(BackgroundFailure::StoragePermissions) => {
                self.storage_warning = Some(BackgroundFailure::StoragePermissions);
            }
            BackgroundEvent::Failure(BackgroundFailure::ReferenceUnavailable) => {
                self.reference_command_failed();
            }
            BackgroundEvent::CredentialsUpdated {
                account,
                failure,
                available_token,
                fallback_available,
            } => {
                self.diagnostics.invalidate();
                self.submission.queue.received_lifecycle_account(None);
                self.submission
                    .accounts
                    .changed(self.credentials.account(), &account);
                self.credentials
                    .updated(account, failure, available_token, fallback_available);
                self.submission
                    .accounts
                    .refresh(self.credentials.account(), self.submission.queue.jobs());
            }
            BackgroundEvent::ReferenceDiagnostic(diagnostic) => {
                self.references.report_diagnostic(diagnostic)
            }
            BackgroundEvent::OcrSaved { ticket, result } => self.receive_ocr_save(ticket, result),
            BackgroundEvent::OcrDraftsLoaded(result) => {
                if !matches!(self.worker, SettingsWorker::Stopped(_)) {
                    self.ocr.load(result);
                }
            }
            BackgroundEvent::OcrPagesOrdered { ticket, result } => self.ocr.ordered(ticket, result),
            BackgroundEvent::OcrSplit { ticket, result } => self.ocr.split_saved(ticket, result),
            BackgroundEvent::OcrCombined { ticket, result } => self.ocr.combined(ticket, result),
            BackgroundEvent::OcrMergeCompared { ticket, result } => {
                self.ocr.compared_drafts(ticket, result);
            }
            BackgroundEvent::OcrOpened {
                ticket,
                checked,
                result,
            } => self.ocr.receive(ticket, checked, result),
            BackgroundEvent::OcrDecisionSaved {
                ticket,
                checked,
                result,
            } => self.ocr.saved(ticket, Some(checked), result),
            BackgroundEvent::OcrAgeChecked { ticket, checked } => self.ocr.checked(ticket, checked),
            BackgroundEvent::OcrCompared { ticket, result } => {
                if let Some((rows, _)) = self
                    .ocr
                    .complete(crate::ocr_browser::Read::Comparison(ticket))
                {
                    rows.review.receive(ticket, result, &rows.order);
                }
            }
            BackgroundEvent::OcrPanelsOpened { request, result } => {
                if let Some((_, preview)) =
                    self.ocr.complete(crate::ocr_browser::Read::Panels(request))
                {
                    preview.receive(request, result);
                }
            }
            BackgroundEvent::ReportsLoaded { reports, selected } => {
                self.receive_drafts(reports, selected)
            }
            BackgroundEvent::ReportEditFinished {
                request,
                id,
                expected,
                result,
            } => self
                .manual
                .edit_finished(request, id, expected, result.map(|report| *report)),
            BackgroundEvent::ReportReviewed {
                expected,
                review,
                snapshot,
            } => {
                let environment = self
                    .game_witness
                    .settings
                    .environment_mapping
                    .environment(review.report().key().environment());
                let current = self.references.snapshot(environment);
                self.manual.reviewed(expected, *review, snapshot, current);
            }
            BackgroundEvent::ReviewFailed {
                id,
                expected,
                error,
            } => self.manual.review_failed(id, expected, error),
            BackgroundEvent::ReportFailed(error) => self.manual.failed(error),
            BackgroundEvent::ReferenceRefreshStarted => self.references.started(),
            BackgroundEvent::ReferenceUpdated {
                live,
                ptu,
                observed_at,
            } => self.update_references(live, ptu, observed_at),
            BackgroundEvent::UpdateChecked(status) => {
                if self.settings.update_checks()
                    == tallyline_workflows::api::model::UpdateChecks::Enabled
                {
                    self.update_status = status;
                }
            }
            BackgroundEvent::GameWitnessLoaded(view) => {
                if let Some(channel) = self.manual.chosen_channel()
                    && self
                        .game_witness
                        .settings
                        .environment_mapping
                        .environment(channel)
                        != view.settings.environment_mapping.environment(channel)
                {
                    self.manual.inspector.clear_hints();
                }
                self.game_channel_draft = view.channel_directory.clone().unwrap_or_default();
                self.game_witness = view;
                self.mapping_loaded = true;
                self.busy = false;
            }
            BackgroundEvent::Failure(notice) => {
                match (&mut self.notice, notice) {
                    (
                        Some(BackgroundFailure::InvalidSettings(existing)),
                        BackgroundFailure::InvalidSettings(issues),
                    ) => {
                        for issue in issues {
                            if !existing.contains(&issue) {
                                existing.push(issue);
                            }
                        }
                    }
                    (_, notice) => self.notice = Some(notice),
                }
                self.busy = false;
            }
            BackgroundEvent::SettingsStopped(notice) => {
                self.worker = SettingsWorker::Stopped(notice);
                self.panel_check.stopped();
                self.ocr_save.stopped();
                self.panel_space = Default::default();
                self.busy = false;
                self.manual.inspector.clear_hints();
                self.captures.settings_stopped();
                self.ocr.load(Err(
                    tallyline_workflows::api::model::OcrDraftError::Unavailable,
                ));
                self.comparison = Default::default();
                self.recovery = Default::default();
                self.folder_preview.stopped();
                self.folder_list.checks.stopped();
                self.folder_list.review.close();
                self.folder_list.imports = Imports::Unavailable;
            }
            BackgroundEvent::LicencesLoaded(catalogue) => {
                self.dialogs.set_licences(Some(catalogue))
            }
            BackgroundEvent::LicencesUnavailable => self.dialogs.set_licences(None),
            BackgroundEvent::SettingsLoaded(settings) => {
                if matches!(self.worker, SettingsWorker::Stopped(_)) {
                    return;
                }
                if settings.display_preferences() != self.settings.display_preferences() {
                    self.diagnostics.invalidate();
                }
                if self.view == View::Onboarding && settings.onboarding_complete() {
                    self.view = View::Home;
                }
                if settings.update_checks()
                    == tallyline_workflows::api::model::UpdateChecks::Disabled
                {
                    self.update_status = tallyline_workflows::api::model::UpdateStatus::NotChecked;
                }
                if self.settings == settings
                    || self.settings.stock_settings() != settings.stock_settings()
                {
                    self.stock_settings_editor = settings.stock_settings().into();
                }
                if self.settings.version_stamp_max_age() != settings.version_stamp_max_age() {
                    self.version_stamp_editor = Default::default();
                }
                self.manual.set_stock_settings(settings.stock_settings());
                if self.settings.ui_scale() != settings.ui_scale() {
                    self.pending_scale = Some(settings.ui_scale());
                }
                if self.settings.panel_reserve() != settings.panel_reserve() {
                    self.panel_space.reserve_changed();
                }
                self.settings = settings;
                self.worker = SettingsWorker::Ready;
                self.notice = None;
                self.busy = false;
            }
        }
    }

    pub(crate) fn database_refusal(&self) -> Option<&BackgroundFailure> {
        match &self.worker {
            SettingsWorker::Stopped(
                refusal @ (BackgroundFailure::RestoreRequired { .. }
                | BackgroundFailure::NewerDatabase
                | BackgroundFailure::NewerDatabaseWithBackup { .. }
                | BackgroundFailure::RollbackRequired
                | BackgroundFailure::InvalidBackup),
            ) => Some(refusal),
            SettingsWorker::Starting | SettingsWorker::Ready | SettingsWorker::Stopped(_) => None,
        }
    }

    /// Returns the persistent action notice.
    #[must_use]
    pub fn notice(&self) -> Option<&BackgroundFailure> {
        if let SettingsWorker::Stopped(notice) = &self.worker {
            return Some(notice);
        }
        self.notice
            .as_ref()
            .or(self.storage_warning.as_ref())
            .or(self.reference_notice.as_ref())
    }

    /// Returns the active primary view.
    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    /// Returns user-driven dialog state.
    #[must_use]
    pub const fn dialogs(&self) -> &DialogPresenter {
        &self.dialogs
    }

    /// Returns to the workspace, or to unfinished onboarding.
    pub fn leave_settings(&mut self) {
        self.view = if self.settings.onboarding_complete() {
            View::Home
        } else {
            View::Onboarding
        };
    }

    pub(crate) fn show_diagnostics(&mut self) {
        self.ocr.hide_panels();
        self.view = View::Diagnostics;
        self.diagnostics.enter();
    }

    /// Opens preferences after a user action.
    pub fn show_settings(&mut self) {
        self.ocr.hide_panels();
        self.view = View::Settings;
    }
}

/// A direct user request that requires durable preferences.
pub enum UserAction {
    /// Select the global mode for future releases only.
    ChangeSubmissionMode(Option<tallyline_shared_kernel::api::model::SubmissionMode>),
    /// Tighten observation age and confirmation lifetime without changing the fixed hard limit.
    ChangeObservationAge(tallyline_shared_kernel::api::model::ObservationAgeSettings),

    /// Persist independently tighten-only stock bands.
    ChangeStockSettings(tallyline_reporting::api::model::StockSettings),
    /// Persist an independent UEX environment for one game channel.
    ChangeEnvironmentMapping(
        tallyline_game::api::model::GameEnvironment,
        tallyline_shared_kernel::api::model::UexEnvironment,
    ),
    /// Persist dismissal of the available release.
    DismissUpdate,
    /// Change permission for daily release metadata checks.
    ChangeUpdateChecks(tallyline_workflows::api::model::UpdateChecks),
    /// Choose a channel directory and revoke the previous opt-in.
    ChooseGameChannel(String),
    /// Refresh only after an explicit user request.
    RefreshWitness,
    /// Enable or disable read-only witness access.
    ChangeWitnessMode(WitnessMode),
    /// Select a colour theme.
    ChooseTheme(Theme),
    /// Choose the language of the interface.
    ChooseLanguage(UiLanguage),
    /// Choose a size for text and controls.
    ChooseUiScale(UiScale),
    /// Choose a free-space reserve for masked panels.
    ChoosePanelReserve(PanelReserve),
    /// Set the maximum age of a game version observation at import.
    ChangeVersionStampMaxAge(VersionStampMaxAge),
    /// Acknowledge the first-launch screen.
    ContinueOnboarding,
}

/// A settings operation handled outside the UI thread.
#[derive(Clone, PartialEq, Eq)]
pub enum SettingsCommand {
    /// Select the global mode for future releases only.
    ChangeSubmissionMode(Option<tallyline_shared_kernel::api::model::SubmissionMode>),
    /// Tighten observation age and confirmation lifetime without changing the fixed hard limit.
    ChangeObservationAge(tallyline_shared_kernel::api::model::ObservationAgeSettings),

    /// Persist independently tighten-only stock bands.
    ChangeStockSettings(tallyline_reporting::api::model::StockSettings),
    /// Persist an independent UEX environment for one game channel.
    ChangeEnvironmentMapping(
        tallyline_game::api::model::GameEnvironment,
        tallyline_shared_kernel::api::model::UexEnvironment,
    ),
    /// Save the explicit release notice dismissal.
    DismissUpdate,
    /// Persist release-check permission.
    ChangeUpdateChecks(tallyline_workflows::api::model::UpdateChecks),
    /// Persist a channel directory and disable witness access.
    ChangeGameChannel(String),
    /// Read sanitised facts under the durable opt-in preference.
    RefreshWitness,
    /// Persist explicit read-only witness access.
    ChangeWitnessMode(WitnessMode),
    /// Save and apply a colour theme.
    ChangeTheme(Theme),
    /// Persist the interface language independently of the game.
    ChangeUiLanguage(UiLanguage),
    /// Save a size for text and controls.
    ChangeUiScale(UiScale),
    /// Save a free-space reserve for masked panels.
    ChangePanelReserve(PanelReserve),
    /// Set the maximum age of a game version observation at import.
    ChangeVersionStampMaxAge(VersionStampMaxAge),
    /// Save acknowledgement of the onboarding screen.
    CompleteOnboarding,
}

impl std::fmt::Debug for SettingsCommand {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ChangeSubmissionMode(mode) => formatter
                .debug_tuple("ChangeSubmissionMode")
                .field(mode)
                .finish(),
            Self::ChangeObservationAge(age) => formatter
                .debug_tuple("ChangeObservationAge")
                .field(age)
                .finish(),
            Self::ChangeEnvironmentMapping(channel, environment) => formatter
                .debug_tuple("ChangeEnvironmentMapping")
                .field(channel)
                .field(environment)
                .finish(),
            Self::ChangeStockSettings(settings) => formatter
                .debug_tuple("ChangeStockSettings")
                .field(settings)
                .finish(),
            Self::DismissUpdate => formatter.write_str("DismissUpdate"),
            Self::ChangeUpdateChecks(checks) => formatter
                .debug_tuple("ChangeUpdateChecks")
                .field(checks)
                .finish(),
            Self::ChangeGameChannel(_) => {
                formatter.write_str("ChangeGameChannel(<local selection>)")
            }
            Self::RefreshWitness => formatter.write_str("RefreshWitness"),
            Self::ChangeWitnessMode(mode) => formatter
                .debug_tuple("ChangeWitnessMode")
                .field(mode)
                .finish(),
            Self::ChangeUiLanguage(language) => formatter
                .debug_tuple("ChangeUiLanguage")
                .field(language)
                .finish(),
            Self::ChangeVersionStampMaxAge(age) => formatter
                .debug_tuple("ChangeVersionStampMaxAge")
                .field(age)
                .finish(),
            Self::ChangePanelReserve(reserve) => formatter
                .debug_tuple("ChangePanelReserve")
                .field(reserve)
                .finish(),
            Self::ChangeUiScale(scale) => {
                formatter.debug_tuple("ChangeUiScale").field(scale).finish()
            }
            Self::ChangeTheme(theme) => formatter.debug_tuple("ChangeTheme").field(theme).finish(),
            Self::CompleteOnboarding => formatter.write_str("CompleteOnboarding"),
        }
    }
}

impl ShellState {
    /// Returns the most recent passive update status.
    #[must_use]
    pub const fn update_status(&self) -> &tallyline_workflows::api::model::UpdateStatus {
        &self.update_status
    }
}

mod reference;

impl ShellState {
    /// Returns manual Draft editing state.
    #[must_use]
    pub const fn manual(&self) -> &crate::api::model::ManualEditor {
        &self.manual
    }
    /// Returns mutable manual input and command state.
    pub fn manual_mut(&mut self) -> &mut crate::api::model::ManualEditor {
        &mut self.manual
    }
    /// Opens manual entry in direct response to a user action.
    pub fn show_manual(&mut self) {
        self.ocr.hide_panels();
        self.view = View::Manual;
    }
}

impl ShellState {
    /// Returns masked credential input and passive account feedback.
    pub fn credentials_mut(&mut self) -> &mut crate::api::model::CredentialSetup {
        &mut self.credentials
    }
    /// Returns safe credential setup state.
    #[must_use]
    pub const fn credentials(&self) -> &crate::api::model::CredentialSetup {
        &self.credentials
    }
}

mod manual_review;

impl ShellState {
    /// Injects validated build display data without deriving a version from UI package metadata.
    pub fn set_build_presentation(&mut self, build: crate::api::model::BuildPresentation) {
        self.submission.release_build =
            matches!(build, crate::api::model::BuildPresentation::Release { .. });
        self.dialogs.set_build_presentation(build);
    }
}

impl ShellState {
    pub(crate) fn show_queue_view(&mut self) {
        self.ocr.hide_panels();
        self.view = View::Queue;
    }
    pub(crate) fn return_to_setup(&mut self) {
        if !self.settings.onboarding_complete() {
            self.ocr.hide_panels();
            self.view = View::Onboarding;
        }
    }
}

mod submission_projection;
