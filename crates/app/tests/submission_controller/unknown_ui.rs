// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queue recovery and explicit receipt decisions after interrupted delivery.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::{
    CpuWorker, CredentialQueue, HttpDriver, SubmissionQueueBridge, SubmissionQueueController,
    SubmissionQueuePreferences,
};
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reporting::api::model::{ReportState, StockSettings};
use tallyline_reporting::api::{ManualReviewer, ReportHistoryRepository, ReportRepository};
use tallyline_shared_kernel::api::model::{ObservationAgeSettings, SubmissionMode, Timestamp};
use tallyline_submission::api::model::{
    JobId, JobPhase, ReceiptDecision, SubmissionJob, SubmissionLifecycle, SubmissionResult,
};
use tallyline_submission::api::{CredentialApplication, SubmissionJobRepository};
use tallyline_ui::api::model::{
    BackgroundEvent, FontFiles, ResolutionQueueAction, SubmissionControl,
};
use tallyline_ui::api::{self, Catalogue, FanKitUnit, ShellState};
use tallyline_workflows::api::model::AppSettings;
use tallyline_workflows::api::{ReceiptEnrichmentStore, SubmissionLifecycleStore};

use super::{Backend, HangingBackend, controller_support, support};

const MODE: SubmissionMode = SubmissionMode::Production;

fn failure(error: impl std::fmt::Debug) -> io::Error {
    io::Error::other(format!("{error:?}"))
}

fn interrupt_delivery(
    posts: &Arc<AtomicUsize>,
) -> io::Result<(PathBuf, CredentialApplication, JobId)> {
    let recorded = Arc::clone(posts);
    let cancelled = Arc::new(AtomicUsize::new(0));
    let cancellation = Arc::clone(&cancelled);
    let (entered, started) = mpsc::sync_channel(1);
    let (driver, client) = HttpDriver::start(move || {
        Ok::<_, ()>(HangingBackend {
            base: Backend(recorded),
            entered,
            accounts: Arc::new(AtomicUsize::new(0)),
            cancelled: cancellation,
        })
    })
    .map_err(failure)?;
    let controller_support::Fixture {
        mut controller,
        application,
        report,
        path,
    } = controller_support::fixture(client, MODE, "unknown-ui").map_err(failure)?;
    let released = controller
        .release_manual(report.id(), report.version(), MODE, &application)
        .map_err(failure)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        controller.tick(&application, None).map_err(failure)?;
        match started.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                assert!(
                    Instant::now() < deadline,
                    "the backend never saw the request"
                );
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(failure("the backend stopped before dispatch"));
            }
        }
    }
    drop(controller);
    driver.finish().map_err(failure)?;
    assert_eq!(cancelled.load(Ordering::SeqCst), 1);
    assert_eq!(posts.load(Ordering::SeqCst), 1);
    Ok((path, application, released.job().id()))
}

fn restart(
    path: &Path,
    id: JobId,
    posts: Arc<AtomicUsize>,
) -> io::Result<(HttpDriver, SubmissionQueueController)> {
    let mut storage = SqliteReferenceCache::open(path).map_err(failure)?;
    let sending = SubmissionJobRepository::load(&mut storage, id)
        .map_err(failure)?
        .ok_or_else(|| failure("persist before dispatch"))?;
    assert_eq!(sending.phase(), JobPhase::Sending);
    let (driver, client) =
        HttpDriver::start(move || Ok::<_, ()>(Backend(posts))).map_err(failure)?;
    let controller = SubmissionQueueController::new(
        storage,
        client,
        || {
            Ok(SubmissionQueuePreferences {
                reviewer: ManualReviewer::new(
                    EnvironmentMapping::default(),
                    StockSettings::default(),
                    None,
                ),
                age: ObservationAgeSettings::default(),
                mode: MODE,
            })
        },
        None,
        support::Fixed,
    )
    .map_err(failure)?;
    Ok((driver, controller))
}

struct QueueView {
    context: egui::Context,
    catalogue: Catalogue,
    unit: FanKitUnit,
    shell: ShellState,
}

impl QueueView {
    fn new(application: &CredentialApplication) -> io::Result<Self> {
        let context = egui::Context::default();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/assets/fonts");
        let read = |name: &str| std::fs::read(root.join(name));
        api::configure_fonts(
            &context,
            FontFiles {
                plex_regular: read("ibm-plex/IBMPlexSans-Regular.ttf")?,
                plex_semibold: read("ibm-plex/IBMPlexSans-SemiBold.ttf")?,
                plex_bold: read("ibm-plex/IBMPlexSans-Bold.ttf")?,
                mono_regular: read("jetbrains-mono/JetBrainsMonoNL-Regular.ttf")?,
                mono_bold: read("jetbrains-mono/JetBrainsMonoNL-Bold.ttf")?,
            },
        );
        let catalogue = Catalogue::english().map_err(failure)?;
        let raster = tallyline_adapter_files::api::decode_logo(include_bytes!(
            "../../../../docs/images/fankit/made-by-the-community.png"
        ))
        .map_err(failure)?;
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [
                usize::try_from(raster.width).map_err(failure)?,
                usize::try_from(raster.height).map_err(failure)?,
            ],
            &raster.rgba,
        );
        let unit = FanKitUnit::new(&context, &catalogue, pixels);
        let mut shell = ShellState::default();
        shell.receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_submission_mode(Some(MODE)),
        ));
        shell.receive(BackgroundEvent::CredentialsUpdated {
            account: application.state().clone(),
            failure: None,
            available_token: false,
            fallback_available: false,
        });
        shell.show_submission_queue();
        Ok(Self {
            context,
            catalogue,
            unit,
            shell,
        })
    }

    fn draw(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 1100.0),
            )),
            events,
            ..Default::default()
        };
        let mut frame = self.context.run_ui(input, |ui| {
            assert!(api::show_shell(ui, &mut self.shell, &self.catalogue, &self.unit).is_empty());
        });
        frame.textures_delta.clear();
        frame
    }

    fn click(&mut self, mark: &str) -> io::Result<SubmissionControl> {
        drop(self.draw(vec![]));
        let before = self.draw(vec![]);
        assert!(visible_text(&before, self.catalogue.text("queue-unknown")).is_some());
        assert!(self.shell.take_submission_command().is_none());
        let pos =
            visible_text(&before, mark).ok_or_else(|| failure(format!("missing action {mark}")))?;
        for pressed in [true, false] {
            drop(self.draw(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]));
        }
        self.shell
            .take_submission_command()
            .ok_or_else(|| failure("missing queue command"))
    }
}

fn visible_text(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
    output.shapes.iter().find_map(|clipped| {
        let egui::Shape::Text(text) = &clipped.shape else {
            return None;
        };
        let rect = text.galley.rect.translate(text.pos.to_vec2());
        (text.galley.job.text == label && clipped.clip_rect.contains_rect(rect))
            .then(|| rect.center())
    })
}

fn assert_local_decision(
    path: &Path,
    unknown: &SubmissionJob,
    decision: ReceiptDecision,
) -> io::Result<()> {
    let mut observed = SqliteReferenceCache::open(path).map_err(failure)?;
    let job = SubmissionJobRepository::load(&mut observed, unknown.id())
        .map_err(failure)?
        .ok_or_else(|| failure("retain the original job"))?;
    assert_eq!(job.attempts(), unknown.attempts());
    assert_eq!(job.result(), unknown.result());
    assert_eq!(job.phase(), JobPhase::OutcomeUnknown);
    assert_eq!(job.unknown_decision(), Some(decision));
    assert!(job.verified_row_receipts().next().is_none());
    assert!(SubmissionLifecycle::try_from_job(&job).is_err());
    assert!(
        observed
            .load_lifecycle(job.id())
            .map_err(failure)?
            .is_none()
    );
    assert!(
        observed
            .receipt_mapping(job.id())
            .map_err(failure)?
            .is_none()
    );
    assert!(
        observed
            .accepted_history()
            .map_err(failure)?
            .records()
            .is_empty()
    );
    let report = observed
        .retained_report(job.request().header().report)
        .map_err(failure)?
        .ok_or_else(|| failure("retain the report"))?;
    let drafts = observed.drafts().map_err(failure)?;
    match decision {
        ReceiptDecision::Received => {
            assert_eq!(report.state(), ReportState::Submitted);
            assert!(drafts.is_empty());
        }
        ReceiptDecision::NotReceived => {
            assert_eq!(report.state(), ReportState::OutcomeUnknown);
            let [draft] = drafts.as_slice() else {
                return Err(failure("expected one separate draft"));
            };
            assert_ne!(draft.id(), report.id());
            assert_eq!(draft.state(), ReportState::Draft);
            assert_eq!(draft.key(), report.key());
            assert!(draft.release_binding().is_none());
            assert!(draft.age_confirmation().is_none());
            assert!(draft.newer_observation_confirmations().is_empty());
            assert_eq!(draft.rows().len(), report.rows().len());
            for (row, source) in draft.rows().iter().zip(report.rows()) {
                assert_eq!(row.commodity(), source.commodity());
                assert_eq!(row.price(), source.price());
                assert_eq!(row.stock(), source.stock());
                assert_eq!(row.status(), source.status());
                assert!(row.price_confirmation().is_none());
                assert!(row.stock_confirmation().is_none());
                assert!(row.status_confirmation().is_none());
            }
            assert!(!job.can_duplicate_unknown());
        }
    }
    Ok(())
}

fn exercise_decision(decision: ReceiptDecision) -> io::Result<()> {
    let posts = Arc::new(AtomicUsize::new(0));
    let (path, application, id) = interrupt_delivery(&posts)?;
    let (driver, controller) = restart(&path, id, Arc::clone(&posts))?;
    let unknown = controller
        .jobs()
        .first()
        .ok_or_else(|| failure("recover the job"))?
        .clone();
    assert_eq!(unknown.id(), id);
    assert_eq!(unknown.phase(), JobPhase::OutcomeUnknown);
    assert_eq!(unknown.result(), Some(&SubmissionResult::Unknown));
    assert_eq!(unknown.attempts().len(), 1);
    assert!(unknown.unknown_decision().is_none());

    let (commands, incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(1);
    let mut bridge = SubmissionQueueBridge::new(controller, incoming, outgoing, || {});
    let mut view = QueueView::new(&application)?;
    let now = Timestamp::from_seconds(1000);
    bridge.poll(&application, None, now)?;
    view.shell.receive(events.try_recv().map_err(failure)?);

    let (mark, explanation) = match decision {
        ReceiptDecision::Received => ("queue-mark_received", "queue-unknown_received"),
        ReceiptDecision::NotReceived => ("queue-mark_not_received", "queue-unknown_not_received"),
    };
    let mark = format!("{} {}", view.catalogue.text(mark), id.0);
    let copy = format!(
        "{} {}",
        view.catalogue.text("queue-duplicate_unknown"),
        id.0
    );
    drop(view.draw(vec![]));
    assert!(visible_text(&view.draw(vec![]), &copy).is_none());
    let command = view.click(&mark)?;
    assert!(matches!(&command, SubmissionControl::Resolve {
        id: selected, expected, action: ResolutionQueueAction::Decide(selected_decision)
    } if *selected == id && *expected == unknown.revision() && *selected_decision == decision));
    assert!(commands.try_send(command).is_ok());
    bridge.poll(&application, None, now)?;
    let event = events.try_recv().map_err(failure)?;
    let BackgroundEvent::SubmissionUpdated(update) = &event else {
        return Err(failure("missing decision update"));
    };
    assert!(update.completed && update.feedback.is_none());
    assert!(update.reports.is_empty());
    assert!(update.mappings.is_empty() && update.lifecycles.is_empty());
    let [decided] = update.jobs.as_slice() else {
        return Err(failure("expected one immutable origin"));
    };
    let revision = decided.revision();
    view.shell.receive(event);
    let after = view.draw(vec![]);
    for key in [
        "queue-unknown",
        explanation,
        "queue-unknown_withdrawal_unavailable",
    ] {
        assert!(
            visible_text(&after, view.catalogue.text(key)).is_some(),
            "missing {key}"
        );
    }
    assert!(visible_text(&after, &mark).is_none());
    assert!(view.shell.take_submission_command().is_none());
    if decision == ReceiptDecision::NotReceived {
        let command = view.click(&copy)?;
        assert!(matches!(&command, SubmissionControl::Resolve {
            id: selected, expected, action: ResolutionQueueAction::DuplicateAsDraft
        } if *selected == id && *expected == revision));
        assert!(commands.try_send(command).is_ok());
        bridge.poll(&application, None, now)?;
        let event = events.try_recv().map_err(failure)?;
        assert!(matches!(&event, BackgroundEvent::SubmissionUpdated(update)
            if update.completed && update.feedback.is_none() && update.jobs.len() == 1
            && update.reports.len() == 1));
        view.shell.receive(event);
        let copied = view.draw(vec![]);
        assert!(visible_text(&copied, &copy).is_none());
        assert!(view.shell.take_submission_command().is_none());
    } else {
        assert!(visible_text(&after, &copy).is_none());
    }
    bridge.poll(&application, None, now)?;
    bridge.shutdown(now)?;
    drop(bridge);
    driver.finish()?;
    assert_eq!(posts.load(Ordering::SeqCst), 1);
    assert_local_decision(&path, &unknown, decision)?;
    std::fs::remove_file(path)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_ui_16_r_nf_11__after_restart_only_explicit_copy_creates_a_fresh_draft()
-> io::Result<()> {
    CpuWorker::start("unknown-ui-contract", || {
        exercise_decision(ReceiptDecision::Received)?;
        exercise_decision(ReceiptDecision::NotReceived)
    })?
    .finish()?
}
