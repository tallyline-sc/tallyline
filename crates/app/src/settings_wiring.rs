// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The single settings worker and bounded UI channels.

mod age_watch;

use crate::location_wiring::{Inspection, LocationWorker};
use age_watch::AgeWatch;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use tallyline_adapter_files::api::{ConfigFile, StorageLayout};
use tallyline_adapter_ocr::api::model::OcrRuntimeLoadToken;
use tallyline_adapter_storage::api::StorageError;
use tallyline_app::api::PendingConnectionTest;
use tallyline_reference_data::api::model::ConnectionResult;
use tallyline_reporting::api::ManualReviewer;
use tallyline_shared_kernel::api::Clock;
use tallyline_ui::api::model::{
    BackgroundEvent, BackgroundFailure, CaptureChoiceError, CaptureReviewFailure, FolderAccess,
    FolderFailure, InvalidSetting, LocalCommand, ReferenceCommand, SettingsCommand,
};
use tallyline_ui::api::wake_up;
use tallyline_workflows::api::model::{AppSettings, OcrDecision, OcrDraftError, PanelReserve};
use tallyline_workflows::api::{OcrDraftStore, SettingsApplication};

type WorkerChannels = (
    SyncSender<LocalCommand>,
    SyncSender<ReferenceCommand>,
    SyncSender<tallyline_ui::api::model::ManualCommand>,
    SyncSender<tallyline_ui::api::model::CredentialCommand>,
    SyncSender<tallyline_ui::api::model::SubmissionControl>,
    Receiver<BackgroundEvent>,
    std::thread::JoinHandle<()>,
    tallyline_app::api::CredentialWorker,
);

pub(crate) fn start(
    context: egui::Context,
    layout: StorageLayout,
    client: tallyline_app::api::HttpClient,
    ocr_token: OcrRuntimeLoadToken,
) -> io::Result<WorkerChannels> {
    let (commands, incoming) = mpsc::sync_channel(1);
    let (reference_commands, reference_incoming) = mpsc::sync_channel(1);
    let (manual_commands, manual_incoming) = mpsc::sync_channel(1);
    let (credential_commands, credential_incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(16);
    let (submission_commands, submission_incoming) = mpsc::sync_channel(1);
    let (activate, activation) = mpsc::sync_channel(1);
    let credential_worker = crate::credential_wiring::start(
        layout.data().join("credentials"),
        credential_incoming,
        outgoing.clone(),
        context.clone(),
        client.clone(),
        activation,
    )?;
    let reference_publication = reference_commands.clone();
    let worker = crate::executor::spawn("tallyline-settings", move || {
        let result = run(
            &incoming,
            &outgoing,
            &context,
            &layout,
            (
                reference_incoming,
                manual_incoming,
                submission_incoming,
                activate,
                reference_publication,
            ),
            client,
            ocr_token,
        );
        if let Err(error) = result {
            let failure = tallyline_app::api::storage_start_failure(&layout, &error);
            if deliver(
                &outgoing,
                &context,
                BackgroundEvent::SettingsStopped(failure),
            )
            .is_err()
            {
                tracing::debug!("Desktop closed before the settings failure was delivered");
            }
        }
    })?;
    Ok((
        commands,
        reference_commands,
        manual_commands,
        credential_commands,
        submission_commands,
        events,
        worker,
        credential_worker,
    ))
}

fn storage_failure(kind: io::ErrorKind, fallback: BackgroundFailure) -> BackgroundFailure {
    if kind == io::ErrorKind::InvalidData {
        BackgroundFailure::StorageInvalid
    } else {
        fallback
    }
}

fn deliver(
    sender: &SyncSender<BackgroundEvent>,
    context: &egui::Context,
    event: BackgroundEvent,
) -> io::Result<()> {
    sender.send(event).map_err(io::Error::other)?;
    wake_up(context);
    Ok(())
}

fn capture_choice_error(error: StorageError) -> CaptureChoiceError {
    match error {
        StorageError::InvalidCache => CaptureChoiceError::Changed,
        StorageError::Database(_)
        | StorageError::InvalidBackup
        | StorageError::RestoreRequired(_)
        | StorageError::Filesystem(_)
        | StorageError::MigrationBackupRequired
        | StorageError::RollbackFailed(_)
        | StorageError::UnsupportedSchema { .. } => CaptureChoiceError::Unconfirmed,
    }
}

fn check_ocr_policy(
    decision: OcrDecision<'_>,
    settings: &AppSettings,
    path: &Path,
) -> Result<(), OcrDraftError> {
    let matches = match decision {
        OcrDecision::ConfirmAge(displayed) => displayed == settings.observation_age(),
        OcrDecision::ConfirmVersion(_)
        | OcrDecision::ObserveEarlier(_)
        | OcrDecision::RecordExpired(_)
        | OcrDecision::ChoosePrice(..)
        | OcrDecision::ChooseStock(..)
        | OcrDecision::ChooseSizes(..)
        | OcrDecision::CorrectPrice(..)
        | OcrDecision::ClearStatus(_)
        | OcrDecision::CorrectStock(..) => true,
        OcrDecision::ConfirmPrice { policy, .. }
        | OcrDecision::SetStatus { policy, .. }
        | OcrDecision::ConfirmStatus { policy, .. }
        | OcrDecision::ConfirmStock { policy, .. } => {
            let game = ConfigFile::new(path.to_owned())
                .load_game_preferences()
                .map_err(|_| OcrDraftError::Unavailable)?;
            let current = ManualReviewer::new(
                game.settings.environment_mapping,
                settings.stock_settings(),
                None,
            );
            game.errors.is_empty() && *policy == current
        }
    };
    matches.then_some(()).ok_or(OcrDraftError::Conflict)
}

type WorkerInputs = (
    Receiver<ReferenceCommand>,
    Receiver<tallyline_ui::api::model::ManualCommand>,
    Receiver<tallyline_ui::api::model::SubmissionControl>,
    SyncSender<Box<dyn tallyline_app::api::CredentialQueue>>,
    SyncSender<ReferenceCommand>,
);

fn run(
    incoming: &Receiver<LocalCommand>,
    outgoing: &SyncSender<BackgroundEvent>,
    context: &egui::Context,
    layout: &StorageLayout,
    workers: WorkerInputs,
    client: tallyline_app::api::HttpClient,
    ocr_token: OcrRuntimeLoadToken,
) -> io::Result<()> {
    let (reference_incoming, manual_incoming, submission_incoming, activate, reference_publication) =
        workers;
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("executable directory is missing"))?;
    let legal_event = match std::fs::read_to_string(directory.join("legal/catalogue.json")) {
        Ok(text) => match tallyline_ui::api::parse_licence_catalogue(&text) {
            Ok(catalogue) => BackgroundEvent::LicencesLoaded(catalogue),
            Err(_) => BackgroundEvent::LicencesUnavailable,
        },
        Err(_) => BackgroundEvent::LicencesUnavailable,
    };
    deliver(outgoing, context, legal_event)?;
    let settings_path = layout.config().join("settings.json");
    let tallyline_app::api::model::PreparedStorage {
        settings: store,
        mut cache,
        startup_issues,
        permissions_warning,
    } = tallyline_app::api::initialise_storage(layout, &crate::update_wiring::SystemClock)?;
    if permissions_warning {
        deliver(
            outgoing,
            context,
            BackgroundEvent::Failure(BackgroundFailure::StoragePermissions),
        )?;
    }
    let loaded = store.load()?;
    deliver(
        outgoing,
        context,
        BackgroundEvent::SettingsLoaded(loaded.settings.clone()),
    )?;
    deliver_panel_space(
        outgoing,
        context,
        layout,
        loaded.settings.panel_reserve(),
        0,
    )?;
    if !loaded.errors.is_empty() {
        deliver(
            outgoing,
            context,
            BackgroundEvent::Failure(BackgroundFailure::InvalidSettings(
                loaded
                    .errors
                    .iter()
                    .map(|issue| InvalidSetting::new(issue.key, Some(&issue.rejected)))
                    .collect(),
            )),
        )?;
    }
    if !startup_issues.is_empty() {
        deliver(
            outgoing,
            context,
            BackgroundEvent::ImportHistory(startup_issues),
        )?;
    }
    cache
        .restore_version_observations(|event| {
            deliver(
                outgoing,
                context,
                BackgroundEvent::GameVersionsObserved(event),
            )
        })
        .map_err(io::Error::other)?;
    cache
        .restore_captures(|capture| {
            deliver(outgoing, context, BackgroundEvent::CaptureImported(capture))
        })
        .map_err(io::Error::other)?;
    deliver(
        outgoing,
        context,
        BackgroundEvent::OcrDraftsLoaded(cache.ocr_drafts()),
    )?;
    let mut capture_store = tallyline_adapter_storage::api::SqliteReferenceCache::open(
        layout.data().join("tallyline.db"),
    )
    .map_err(io::Error::other)?;
    let deliver_choice = |ticket, outcome| {
        deliver(
            outgoing,
            context,
            BackgroundEvent::CaptureAssignment { ticket, outcome },
        )
    };
    let mut locations = LocationWorker::try_new(ocr_token, layout.data())?;
    let (release_refresh, release_owner) = tallyline_app::api::ReleaseReferenceClient::channel();
    crate::submission_wiring::activate(
        layout.clone(),
        client.clone(),
        (submission_incoming, outgoing.clone(), reference_publication),
        &activate,
        context.clone(),
        release_refresh,
    )?;
    deliver_game(outgoing, context, &settings_path)?;
    let mut reference_worker = crate::reference_wiring::start(
        cache,
        reference_incoming,
        outgoing.clone(),
        context.clone(),
        client.clone(),
        layout.data().join("tallyline.db"),
        release_owner,
    )?;
    reference_worker.set_import_version_age(loaded.settings.version_stamp_max_age());
    let manual_context = context.clone();
    let manual_worker = tallyline_app::api::ManualWorker::start_local(
        layout,
        crate::update_wiring::SystemClock,
        manual_incoming,
        outgoing.clone(),
        move || wake_up(&manual_context),
    )?;
    let mut settings = SettingsApplication::new(loaded.settings, store);
    let installed = tallyline_app::api::compiled_build_information()
        .map_err(|_| io::Error::other("compiled build information is invalid"))?
        .update_baseline();
    deliver(
        outgoing,
        context,
        BackgroundEvent::UpdateChecked(settings.settings().cached_update(installed)),
    )?;
    #[cfg(windows)]
    let imports = {
        let repaint = context.clone();
        let worker = tallyline_app::api::AttachmentWorker::start(move || wake_up(&repaint))?;
        deliver(outgoing, context, BackgroundEvent::FolderImportAvailable)?;
        worker
    };
    let folder_context = context.clone();
    let folders = tallyline_app::api::FolderPreviewWorker::start(
        crate::update_wiring::SystemClock,
        outgoing.clone(),
        move || wake_up(&folder_context),
    )?;
    let (update_requests, update_results, update_worker) = crate::update_wiring::start(installed)?;
    let mut checking = false;
    let result = (|| {
        let mut connection: Option<PendingConnectionTest> = None;
        let mut age_watch: Option<AgeWatch> = None;
        let publish = |result| {
            deliver(
                outgoing,
                context,
                BackgroundEvent::ConnectionTested {
                    result,
                    observed_at: crate::update_wiring::SystemClock.now(),
                },
            )
        };
        loop {
            if let Some(watch) = &mut age_watch
                && let Some(event) = watch.poll(
                    settings.settings().observation_age(),
                    crate::update_wiring::SystemClock.now(),
                )
            {
                deliver(outgoing, context, event)?;
            }
            if let Some(reply) = locations.poll() {
                deliver(outgoing, context, reply)?;
            }
            if let Some(result) = connection
                .as_mut()
                .and_then(PendingConnectionTest::poll_result)
            {
                connection = None;
                publish(result)?;
            }
            match update_results.try_recv() {
                Ok(status) => {
                    checking = false;
                    let status = match settings.record_update(status, installed) {
                        Ok(status) => status,
                        Err(_) => settings.settings().resolve_update(
                            installed,
                            tallyline_workflows::api::model::UpdateStatus::Unavailable,
                        ),
                    };
                    deliver(outgoing, context, BackgroundEvent::UpdateChecked(status))?;
                }
                Err(mpsc::TryRecvError::Empty) => (),
                Err(mpsc::TryRecvError::Disconnected) => {
                    if checking {
                        checking = false;
                        deliver(
                            outgoing,
                            context,
                            BackgroundEvent::UpdateChecked(settings.settings().resolve_update(
                                installed,
                                tallyline_workflows::api::model::UpdateStatus::Unavailable,
                            )),
                        )?;
                    }
                }
            }
            let update_unavailable =
                match settings.begin_update_check(&crate::update_wiring::SystemClock) {
                    Ok(true) => {
                        checking = true;
                        update_requests.try_send(()).is_err()
                    }
                    Ok(false) => false,
                    Err(_) => true,
                };
            if update_unavailable {
                deliver(
                    outgoing,
                    context,
                    BackgroundEvent::UpdateChecked(settings.settings().resolve_update(
                        installed,
                        tallyline_workflows::api::model::UpdateStatus::Unavailable,
                    )),
                )?;
            }
            let wait = if checking || connection.is_some() || locations.busy() {
                std::time::Duration::from_millis(500)
            } else {
                std::time::Duration::from_secs(60)
            };
            let wait = age_watch.as_ref().map_or(wait, |watch| {
                watch.limit_wait(wait, crate::update_wiring::SystemClock.now())
            });
            let command = match incoming.recv_timeout(wait) {
                Ok(LocalCommand::Settings(command)) => command,
                Ok(LocalCommand::AssignCapture {
                    ticket,
                    expected,
                    chosen,
                }) => {
                    let outcome = capture_store
                        .assign_capture(expected, chosen)
                        .map_err(capture_choice_error);
                    deliver_choice(ticket, outcome)?;
                    continue;
                }
                Ok(LocalCommand::ConfirmCaptureTime {
                    ticket,
                    expected,
                    at,
                    check,
                }) => {
                    use tallyline_workflows::api::model::CaptureTimeLimit;
                    let now = crate::update_wiring::SystemClock.now();
                    let outcome = match check.validate(at, now) {
                        Err(CaptureTimeLimit::Future) => Err(CaptureChoiceError::Future),
                        Err(CaptureTimeLimit::Expired) => Err(CaptureChoiceError::Expired),
                        Ok(()) => capture_store
                            .confirm_capture_time(expected, at, now)
                            .map_err(capture_choice_error),
                    };
                    deliver_choice(ticket, outcome)?;
                    continue;
                }
                Ok(LocalCommand::CheckPanelSpace { write_bytes }) => {
                    deliver_panel_space(
                        outgoing,
                        context,
                        layout,
                        settings.settings().panel_reserve(),
                        write_bytes,
                    )?;
                    continue;
                }
                Ok(LocalCommand::CheckPanelUsage) => {
                    if let Some(reply) =
                        locations.submit(Inspection::PanelUsage(layout.data().to_owned()))
                    {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CombineOcr(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Combine(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::SplitOcr(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Split(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::OrderOcrPages(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Order(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::PreviewOcrMerge(request)) => {
                    let result = capture_store.preview_ocr_merge(&request.shown, request.other);
                    deliver(
                        outgoing,
                        context,
                        BackgroundEvent::OcrMergeCompared {
                            ticket: request.ticket,
                            result,
                        },
                    )?;
                    continue;
                }
                Ok(LocalCommand::OpenOcr { ticket, id }) => {
                    let result = capture_store
                        .open_ocr(id)
                        .and_then(|draft| draft.map(Box::new).ok_or(OcrDraftError::Invalid));
                    let checked = crate::update_wiring::SystemClock.now();
                    age_watch = result.as_deref().ok().and_then(|draft| {
                        AgeWatch::schedule(
                            ticket,
                            draft,
                            settings.settings().observation_age(),
                            checked,
                        )
                    });
                    deliver(
                        outgoing,
                        context,
                        BackgroundEvent::OcrOpened {
                            ticket,
                            checked,
                            result,
                        },
                    )?;
                    continue;
                }
                Ok(LocalCommand::DecideOcr(request)) => {
                    let ticket = request.ticket;
                    let age = settings.settings().observation_age();
                    let decision = request.decision();
                    let policy = check_ocr_policy(decision, settings.settings(), &settings_path);
                    let clock = crate::update_wiring::SystemClock;
                    let result = policy
                        .and_then(|()| {
                            capture_store.apply_ocr_decision(&request.shown, decision, &clock)
                        })
                        .map(Box::new);
                    let checked = clock.now();
                    age_watch = AgeWatch::schedule(
                        ticket,
                        result.as_deref().unwrap_or(&request.shown),
                        age,
                        checked,
                    );
                    deliver(
                        outgoing,
                        context,
                        BackgroundEvent::OcrDecisionSaved {
                            ticket,
                            checked,
                            result,
                        },
                    )?;
                    continue;
                }
                Ok(LocalCommand::OpenOcrPanels(request)) => {
                    let reply = match capture_store.open_ocr_page(request.key) {
                        Ok(page) => locations.submit(Inspection::Panels {
                            request,
                            data: layout.data().to_owned(),
                            page: Box::new(page),
                        }),
                        Err(error) => Some(BackgroundEvent::OcrPanelsOpened {
                            request,
                            result: Err(error),
                        }),
                    };
                    if let Some(reply) = reply {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::InspectCapture(request)) => {
                    let refused = |reason| BackgroundEvent::CaptureReviewed {
                        ticket: request.ticket,
                        result: Err(reason),
                    };
                    let reply = match capture_store.review_source(request.id) {
                        Ok(Some(file)) => locations.submit(Inspection::Capture { file, request }),
                        Ok(None) => Some(refused(CaptureReviewFailure::NotReady)),
                        Err(_) => Some(refused(CaptureReviewFailure::Unavailable)),
                    };
                    if let Some(reply) = reply {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckLocation(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Selector(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckShop(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Shop(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckShopTerminals(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Terminals(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckOcr(check)) => {
                    if let Some(reply) = locations.submit(Inspection::Compare(check)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckShopGroup(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Group(request)) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::SaveOcr(request)) => {
                    if let Some(reply) = locations.submit(Inspection::Save {
                        request,
                        reserve: settings.settings().panel_reserve(),
                    }) {
                        deliver(outgoing, context, reply)?;
                    }
                    continue;
                }
                Ok(LocalCommand::ReviewRefusal(lookup)) => {
                    let result = tallyline_app::api::review_refusal(&capture_store, &lookup);
                    deliver(
                        outgoing,
                        context,
                        BackgroundEvent::RefusalReviewed {
                            ticket: lookup.ticket,
                            result,
                        },
                    )?;
                    continue;
                }
                #[cfg(windows)]
                Ok(LocalCommand::ImportFolders(request)) => {
                    if imports
                        .import_session(
                            layout,
                            crate::update_wiring::SystemClock,
                            *request,
                            reference_worker.imports(),
                        )
                        .is_err()
                    {
                        deliver(outgoing, context, BackgroundEvent::FolderImportRefused)?;
                    }
                    continue;
                }
                #[cfg(not(windows))]
                Ok(LocalCommand::ImportFolders(_)) => {
                    deliver(outgoing, context, BackgroundEvent::FolderImportRefused)?;
                    continue;
                }
                Ok(LocalCommand::PreviewFolder(request)) => {
                    if let Err(ticket) = folders.submit(request) {
                        deliver(
                            outgoing,
                            context,
                            BackgroundEvent::FolderPreviewed {
                                ticket,
                                result: Err(FolderFailure::Busy),
                            },
                        )?;
                    }
                    continue;
                }
                Ok(LocalCommand::ConfirmFolder(request)) => {
                    if let Err(ticket) = folders.confirm(request) {
                        deliver(
                            outgoing,
                            context,
                            BackgroundEvent::FolderConfirmed {
                                ticket,
                                result: Err(FolderFailure::Busy),
                            },
                        )?;
                    }
                    continue;
                }
                Ok(LocalCommand::CheckFolder(check)) => {
                    if let Err(ticket) = folders.check(check) {
                        deliver(
                            outgoing,
                            context,
                            BackgroundEvent::FolderChecked {
                                ticket,
                                access: FolderAccess::Busy,
                            },
                        )?;
                    }
                    continue;
                }
                Ok(LocalCommand::TestConnection) => {
                    if connection.is_none() {
                        match client.begin_connection_test() {
                            Ok(pending) => connection = Some(pending),
                            Err(_) => publish(ConnectionResult::Unavailable)?,
                        }
                    }
                    continue;
                }
                Ok(LocalCommand::SaveDiagnostics { directory, export }) => {
                    let result = tallyline_app::api::save_local_diagnostics(
                        std::path::Path::new(&directory),
                        export,
                    );
                    deliver(outgoing, context, BackgroundEvent::DiagnosticsSaved(result))?;
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let app_command = match &command {
                SettingsCommand::ChangeSubmissionMode(_)
                | SettingsCommand::ChangeObservationAge(_)
                | SettingsCommand::ChangeStockSettings(_)
                | SettingsCommand::ChangeUiLanguage(_)
                | SettingsCommand::ChangeUiScale(_)
                | SettingsCommand::ChangePanelReserve(_)
                | SettingsCommand::ChangeVersionStampMaxAge(_)
                | SettingsCommand::ChangeTheme(_)
                | SettingsCommand::CompleteOnboarding
                | SettingsCommand::ChangeUpdateChecks(_)
                | SettingsCommand::DismissUpdate => true,
                SettingsCommand::ChangeEnvironmentMapping(_, _)
                | SettingsCommand::ChangeWitnessMode(_)
                | SettingsCommand::ChangeGameChannel(_)
                | SettingsCommand::RefreshWitness => false,
            };
            let reserve_changed = matches!(command, SettingsCommand::ChangePanelReserve(_));
            let update_command = matches!(
                command,
                SettingsCommand::DismissUpdate | SettingsCommand::ChangeUpdateChecks(_)
            );
            let result = match command {
                SettingsCommand::ChangeSubmissionMode(mode) => {
                    settings.change_submission_mode(mode)
                }
                SettingsCommand::ChangeObservationAge(age) => settings.change_observation_age(age),
                SettingsCommand::ChangeEnvironmentMapping(channel, environment) => {
                    crate::game_wiring::change_mapping(settings_path.clone(), channel, environment)
                }
                SettingsCommand::DismissUpdate => settings.dismiss_update(),
                SettingsCommand::ChangeUpdateChecks(checks) => {
                    settings.change_update_checks(checks)
                }
                SettingsCommand::ChangeStockSettings(value) => {
                    settings.change_stock_settings(value)
                }
                SettingsCommand::ChangeUiLanguage(language) => {
                    settings.change_ui_language(language)
                }
                SettingsCommand::ChangeUiScale(scale) => settings.change_ui_scale(scale),
                SettingsCommand::ChangeVersionStampMaxAge(age) => {
                    settings.change_version_stamp_max_age(age).map(|()| {
                        reference_worker.set_import_version_age(age);
                    })
                }
                SettingsCommand::ChangePanelReserve(reserve) => {
                    settings.change_panel_reserve(reserve)
                }
                SettingsCommand::ChangeTheme(theme) => settings.change_theme(theme),
                SettingsCommand::CompleteOnboarding => settings.complete_onboarding(),
                SettingsCommand::ChangeWitnessMode(mode) => {
                    crate::game_wiring::change_mode(settings_path.clone(), mode)
                }
                SettingsCommand::ChangeGameChannel(channel) => {
                    ConfigFile::new(settings_path.clone()).change_game_channel(&channel)
                }
                SettingsCommand::RefreshWitness => Ok(()),
            };
            match result {
                Ok(()) => {
                    if app_command {
                        deliver(
                            outgoing,
                            context,
                            BackgroundEvent::SettingsLoaded(settings.settings().clone()),
                        )?;
                        if reserve_changed {
                            deliver_panel_space(
                                outgoing,
                                context,
                                layout,
                                settings.settings().panel_reserve(),
                                0,
                            )?;
                        }
                        if update_command {
                            deliver(
                                outgoing,
                                context,
                                BackgroundEvent::UpdateChecked(
                                    settings.settings().cached_update(installed),
                                ),
                            )?;
                        }
                    } else {
                        deliver_game(outgoing, context, &settings_path)?;
                    }
                }
                Err(error) => deliver(
                    outgoing,
                    context,
                    BackgroundEvent::Failure(storage_failure(
                        error.kind(),
                        BackgroundFailure::SettingsSave,
                    )),
                )?,
            }
        }
        Ok(())
    })();
    let location_result = locations.finish();
    let folder_result = folders.finish();
    #[cfg(windows)]
    let import_result = imports.finish();
    let manual_result = manual_worker.finish();
    let reference_result = reference_worker.finish();
    drop(update_requests);
    update_worker
        .join()
        .map_err(|_| io::Error::other("update worker terminated unexpectedly"))?;
    location_result?;
    folder_result?;
    #[cfg(windows)]
    import_result?;
    manual_result?;
    reference_result?;
    result
}

pub(crate) fn profile_path(key: &str) -> io::Result<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing profile directory: {key}"),
            )
        })
}

pub(crate) fn storage_layout() -> io::Result<StorageLayout> {
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "executable directory missing"))?;
    if directory.join("portable.marker").is_file() {
        return Ok(StorageLayout::portable(directory));
    }
    #[cfg(windows)]
    return Ok(StorageLayout::installed_windows(
        &profile_path("APPDATA")?,
        &profile_path("LOCALAPPDATA")?,
    ));
    #[cfg(unix)]
    {
        let home = profile_path("HOME")?;
        let xdg = |key: &str, default: &str| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|value| value.is_absolute())
                .unwrap_or_else(|| home.join(default))
        };
        Ok(StorageLayout::installed_linux(
            &xdg("XDG_CONFIG_HOME", ".config"),
            &xdg("XDG_DATA_HOME", ".local/share"),
            &xdg("XDG_STATE_HOME", ".local/state"),
            &xdg("XDG_CACHE_HOME", ".cache"),
        ))
    }
}

fn deliver_panel_space(
    sender: &SyncSender<BackgroundEvent>,
    context: &egui::Context,
    layout: &StorageLayout,
    reserve: PanelReserve,
    write_bytes: u64,
) -> io::Result<()> {
    let space = tallyline_adapter_files::api::ocr_panel_space(
        layout.data(),
        reserve,
        write_bytes,
        tallyline_adapter_platform::api::available_local_bytes,
    );
    deliver(
        sender,
        context,
        BackgroundEvent::PanelSpaceChecked {
            reserve,
            write_bytes,
            space,
        },
    )
}

fn deliver_game(
    sender: &SyncSender<BackgroundEvent>,
    context: &egui::Context,
    path: &std::path::Path,
) -> io::Result<()> {
    let (view, issues) = crate::game_wiring::view(&ConfigFile::new(path.to_owned()))?;
    deliver(sender, context, BackgroundEvent::GameWitnessLoaded(view))?;
    if !issues.is_empty() {
        deliver(
            sender,
            context,
            BackgroundEvent::Failure(BackgroundFailure::InvalidSettings(issues)),
        )?;
    }
    Ok(())
}
