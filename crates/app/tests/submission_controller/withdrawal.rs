// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selected-row withdrawal retains remote completion until all local projections commit.

#![cfg(test)]

#[path = "withdrawal/account.rs"]
mod account;
#[path = "withdrawal/admission.rs"]
mod admission;
#[path = "withdrawal/bridge.rs"]
mod bridge;
#[path = "withdrawal/quota.rs"]
mod quota;
#[path = "withdrawal/recovery.rs"]
mod recovery;
#[path = "withdrawal/scenario.rs"]
mod scenario;

use super::{ProductionBackend, controller_support};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_uex::api::ReadError;
use tallyline_adapter_uex::api::model::PreparedUexSubmission;
use tallyline_app::api::{
    CpuWorker, HttpBackend, HttpDriver, SubmissionQueueController, SubmissionQueuePreferences,
};
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reference_data::api::AcceptedPriorHistoryStore;
use tallyline_reference_data::api::model::{
    Endpoint, EndpointData, LocalPriorProjection, LocalPriorRevocation, TerminalPriors,
};
use tallyline_reporting::api::model::{ReportState, StockSettings};
use tallyline_reporting::api::{ManualReviewer, ReportHistoryRepository};
use tallyline_shared_kernel::api::model::{
    ObservationAgeSettings, SubmissionJobId, SubmissionMode, TerminalId, Timestamp,
};
use tallyline_submission::api::SubmissionSchedule;
use tallyline_submission::api::model::{
    CredentialFailure, CredentialValues, LifecycleRefresh, RowEditability, ScheduleDecision,
    SubmissionJob, SubmissionRequest, SubmissionResult, TokenQuotaObservation,
    UexLifecycleObservation, UexReportStatus, ValidatedAccount, VerifiedUexReport, WithdrawalClaim,
    WithdrawalFailure, WithdrawalOutcome, WithdrawalResponse, WithdrawalSelection,
};
use tallyline_workflows::api::{
    EventOutbox, OutboxKind, SubmissionLifecycleStore, SubmissionQueueStore,
    SubmissionWithdrawalStore,
};

struct WithdrawalClock(Arc<AtomicU64>);
impl tallyline_shared_kernel::api::Clock for WithdrawalClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(self.0.load(Ordering::SeqCst))
    }
}

struct WithdrawalBackend {
    base: ProductionBackend,
    path: std::path::PathBuf,
    calls: Arc<AtomicUsize>,
    release: Arc<AtomicBool>,
    refusal: Option<WithdrawalFailure>,
    quota: std::sync::Mutex<Option<TokenQuotaObservation>>,
    checks: Option<std::sync::mpsc::Sender<scenario::CheckReply>>,
}
impl HttpBackend for WithdrawalBackend {
    async fn fetch(&self, endpoint: Endpoint) -> Result<EndpointData, ReadError> {
        self.base.fetch(endpoint).await
    }
    async fn fetch_terminal_priors(
        &self,
        ids: Vec<TerminalId>,
    ) -> Result<Vec<TerminalPriors>, ReadError> {
        self.base.fetch_terminal_priors(ids).await
    }
    async fn validate(
        &self,
        values: CredentialValues,
    ) -> Result<ValidatedAccount, CredentialFailure> {
        self.base.validate(values).await
    }
    async fn verify_receipts(
        &self,
        job: SubmissionJob,
        values: CredentialValues,
        token: Option<String>,
    ) -> Option<Vec<VerifiedUexReport>> {
        self.base.verify_receipts(job, values, token).await
    }
    async fn submit(
        &self,
        prepared: PreparedUexSubmission,
        values: CredentialValues,
        token: Option<String>,
    ) -> SubmissionResult {
        self.base.submit(prepared, values, token).await
    }
    async fn recheck_account(
        &self,
        key: tallyline_adapter_uex::api::SecretKey,
        account: String,
    ) -> tallyline_submission::api::model::SubmissionPauseReason {
        use tallyline_submission::api::SubmissionServiceFenceRepository;
        let mut observer = SqliteReferenceCache::open(&self.path).expect("observe refusal");
        let holds = observer.service_fences().expect("read service blocks");
        assert!(holds.iter().any(|fence| fence.withdrawal().is_some()));
        assert_eq!(account, "dummy-a");
        assert_eq!(key, tallyline_adapter_uex::api::SecretKey::new("dummy-key"));
        drop(observer);
        let (reply, result) = tokio::sync::oneshot::channel();
        self.checks
            .as_ref()
            .expect("unexpected key read")
            .send(reply)
            .expect("observe key read");
        result.await.expect("controlled key result")
    }

    fn take_quota_observations(&self) -> Vec<TokenQuotaObservation> {
        self.quota
            .lock()
            .expect("quota buffer")
            .take()
            .into_iter()
            .collect()
    }

    async fn withdraw_row(
        &self,
        claim: WithdrawalClaim,
        values: CredentialValues,
        _: Option<String>,
    ) -> Result<WithdrawalResponse, WithdrawalFailure> {
        {
            let mut observer = SqliteReferenceCache::open(&self.path).unwrap();
            let durable = observer.load_withdrawal(claim.job()).unwrap().unwrap();
            assert_eq!(
                durable.pending(claim.row()),
                Some(&claim),
                "The exact operation must commit before DELETE starts"
            );
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        while !self.release.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        if self.refusal == Some(WithdrawalFailure::DailyQuota) {
            *self.quota.lock().expect("quota response") =
                Some(quota::observation(values.token_scope()));
        }
        if let Some(reason) = self.refusal {
            return Err(reason);
        }
        let id = claim.receipt().id();
        WithdrawalResponse::try_removed(claim, id, Timestamp::from_seconds(1004))
            .map_err(|_| WithdrawalFailure::InvalidResponse)
    }
}

fn prevent_save(path: &std::path::Path) -> rusqlite::Connection {
    let fault = rusqlite::Connection::open(path).expect("fault connection");
    fault.execute_batch("CREATE TRIGGER refuse_withdrawal BEFORE INSERT ON domain_outbox WHEN NEW.event_source='submission_withdrawal' BEGIN SELECT RAISE(ABORT,'injected withdrawal save failure'); END;").expect("block removal save");
    fault
}

fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "Withdrawal controller did not reach the expected public state"
        );
        std::thread::yield_now();
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_10_r_val_7_q_manual_r_nf_11__selected_row_withdrawal_is_durable_atomic_and_never_replays_delete()
 {
    CpuWorker::start("withdrawal-controller-contract", || {
        exercise_withdrawal(SaveDuring::Tick);
        exercise_withdrawal(SaveDuring::Shutdown);
    })
    .unwrap()
    .finish()
    .unwrap();
}

enum SaveDuring {
    Tick,
    Shutdown,
}

fn check_reference_publication(
    controller: SubmissionQueueController,
    application: &tallyline_submission::api::CredentialApplication,
    observer: &mut SqliteReferenceCache,
) {
    use std::sync::mpsc;
    use tallyline_app::api::{CredentialQueue, SubmissionQueueBridge};
    use tallyline_ui::api::model::BackgroundEvent;

    let pending = observer.pending_events().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].kind(), OutboxKind::RowWithdrawalChanged);
    let (_commands, incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(1);
    let (references, updates) = mpsc::sync_channel(1);
    references.send(()).unwrap();
    let mut bridge = SubmissionQueueBridge::new(controller, incoming, outgoing, || {})
        .with_reference_publication(move || references.try_send(()).is_ok());
    let now = Timestamp::from_seconds(1064);
    bridge.poll(application, None, now).unwrap();
    assert!(matches!(
        events.try_recv().unwrap(),
        BackgroundEvent::SubmissionUpdated(_)
    ));
    bridge.poll(application, None, now).unwrap();
    assert_eq!(observer.pending_events().unwrap(), pending);
    updates.try_recv().unwrap();
    bridge.poll(application, None, now).unwrap();
    updates
        .try_recv()
        .expect("the reference owner must receive the withdrawal");
    assert!(observer.pending_events().unwrap().is_empty());
    bridge.poll(application, None, now).unwrap();
    assert!(updates.try_recv().is_err());
    bridge.shutdown(now).unwrap();
}

fn exercise_withdrawal(save_during: SaveDuring) {
    let seconds = Arc::new(AtomicU64::new(1004));
    let calls = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(AtomicBool::new(false));
    let posts = Arc::new(AtomicUsize::new(0));
    let path = std::env::temp_dir().join(format!(
        "tallyline-controller-withdrawal-{}.db",
        std::process::id()
    ));
    let backend = WithdrawalBackend {
        base: ProductionBackend {
            posts: Arc::clone(&posts),
            lookups: Arc::new(AtomicUsize::new(0)),
        },
        path: path.clone(),
        calls: Arc::clone(&calls),
        release: Arc::clone(&release),
        refusal: None,
        quota: std::sync::Mutex::default(),
        checks: None,
    };
    let (driver, client) = HttpDriver::start(move || Ok::<_, ()>(backend)).unwrap();
    let controller_support::Fixture {
        mut controller,
        application,
        path: fixture_path,
        ..
    } = controller_support::fixture_with_clock(
        client.clone(),
        SubmissionMode::Production,
        "withdrawal",
        WithdrawalClock(Arc::clone(&seconds)),
    )
    .unwrap();
    assert_eq!(path, fixture_path);
    controller.shutdown().unwrap();
    drop(controller);
    let super::withdrawal_origin::Origin {
        mut store,
        job: original,
        report: original_report,
        lifecycle,
        receipts,
    } = super::withdrawal_origin::accepted(&path);
    let original_priors = store.accepted_history().unwrap();
    assert_eq!(original_priors.records().len(), 3);
    assert_eq!(original_report.state(), ReportState::Submitted);
    let row = original.request().rows()[0].id();
    let mut candidate_header = original.request().header().clone();
    candidate_header.report = tallyline_shared_kernel::api::model::ReportId(99999);
    let candidate = SubmissionJob::queued(
        SubmissionJobId(99999),
        SubmissionRequest::new(candidate_header, vec![original.request().rows()[0].clone()])
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        SubmissionSchedule::assess_with_clearances(
            &candidate,
            std::slice::from_ref(&original),
            &store.withdrawal_clearances().unwrap(),
            Timestamp::from_seconds(1005)
        ),
        ScheduleDecision::WaitingUntil(Timestamp::from_seconds(1200))
    );
    for event in store.pending_events().unwrap() {
        store.mark_delivered(event).unwrap();
    }
    drop(store);
    let mut controller = SubmissionQueueController::new(
        SqliteReferenceCache::open(&path).unwrap(),
        client,
        || {
            Ok(SubmissionQueuePreferences {
                reviewer: ManualReviewer::new(
                    EnvironmentMapping::default(),
                    StockSettings::default(),
                    None,
                ),
                age: ObservationAgeSettings::default(),
                mode: SubmissionMode::Production,
            })
        },
        None,
        WithdrawalClock(Arc::clone(&seconds)),
    )
    .unwrap();
    controller
        .withdraw_selected(
            original.id(),
            original.revision(),
            WithdrawalSelection {
                row,
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: None,
            },
            &application,
            None,
        )
        .unwrap();
    until(|| {
        controller.tick(&application, None).unwrap();
        calls.load(Ordering::SeqCst) == 1
    });
    let mut observer = SqliteReferenceCache::open(&path).unwrap();
    assert_eq!(observer.accepted_history().unwrap(), original_priors);
    assert_eq!(
        observer
            .retained_report(original.request().header().report)
            .unwrap()
            .unwrap(),
        original_report
    );
    let fault = prevent_save(&path);
    release.store(true, Ordering::SeqCst);
    until(|| {
        controller.tick(&application, None).unwrap();
        controller.withdrawal_failure().is_some()
    });
    assert_eq!(observer.accepted_history().unwrap(), original_priors);
    assert!(observer.withdrawal_clearances().unwrap().is_empty());
    assert!(controller.withdrawal_clearances().is_empty());
    assert_eq!(
        observer
            .retained_report(original.request().header().report)
            .unwrap()
            .unwrap(),
        original_report
    );
    assert!(
        observer
            .pending_events()
            .unwrap()
            .iter()
            .all(|event| event.kind() != OutboxKind::RowWithdrawalChanged)
    );
    let newer_read = observer
        .claim_lifecycle_read(
            &original,
            LifecycleRefresh::Manual,
            Timestamp::from_seconds(1062),
        )
        .unwrap()
        .unwrap();
    let newer: Vec<_> = receipts
        .iter()
        .map(|receipt| {
            UexLifecycleObservation::new(
                receipt.clone(),
                UexReportStatus::Approved,
                RowEditability::Editable,
                Timestamp::from_seconds(1063),
            )
        })
        .collect();
    let newer_lifecycle = observer.commit_lifecycle_read(&newer_read, &newer).unwrap();
    for event in observer.pending_events().unwrap() {
        assert_eq!(event.kind(), OutboxKind::UexReportStatusChanged);
        observer.mark_delivered(event).unwrap();
    }
    seconds.store(1064, Ordering::SeqCst);
    for _ in 0..3 {
        controller.tick(&application, None).unwrap();
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(
        controller.shutdown().is_err(),
        "a sealed outcome still needs a durable save"
    );
    assert!(controller.withdrawal_busy());
    fault
        .execute_batch("DROP TRIGGER refuse_withdrawal")
        .unwrap();
    match save_during {
        SaveDuring::Tick => assert!(controller.tick(&application, None).unwrap()),
        SaveDuring::Shutdown => controller.shutdown().unwrap(),
    }
    assert!(!controller.withdrawal_busy());
    assert_eq!(
        controller.lifecycles(),
        std::slice::from_ref(&newer_lifecycle)
    );
    let committed = observer.load_withdrawal(original.id()).unwrap().unwrap();
    assert_eq!(controller.withdrawal(original.id()), Some(&committed));
    assert_eq!(
        controller.withdrawal_clearances(),
        observer.withdrawal_clearances().unwrap()
    );
    assert_eq!(
        committed.outcome(row),
        Some(&WithdrawalOutcome::Succeeded(Timestamp::from_seconds(1004)))
    );
    assert!(
        receipts
            .iter()
            .skip(1)
            .all(|receipt| committed.outcome(receipt.row()).is_none())
    );
    let prior = observer.accepted_history().unwrap();
    assert_eq!(
        prior.records()[0].projection(),
        LocalPriorProjection::Revoked(LocalPriorRevocation::Withdrawn)
    );
    assert_eq!(&prior.records()[1..], &original_priors.records()[1..]);
    let report = observer
        .retained_report(original.request().header().report)
        .unwrap()
        .unwrap();
    assert_eq!(report.state(), ReportState::Submitted);
    assert_eq!(report.withdrawn_rows(), &[row]);
    assert_eq!(report.rows(), original_report.rows());
    assert_eq!(report.release_binding(), original_report.release_binding());
    assert_eq!(
        observer.load_lifecycle(original.id()).unwrap(),
        Some(newer_lifecycle.clone())
    );
    assert_eq!(
        SubmissionSchedule::assess_with_clearances(
            &candidate,
            std::slice::from_ref(&original),
            &observer.withdrawal_clearances().unwrap(),
            Timestamp::from_seconds(1005)
        ),
        ScheduleDecision::Ready
    );
    let partition = SubmissionSchedule::cooldown_partition_with_clearances(
        &candidate,
        std::slice::from_ref(&original),
        &observer.withdrawal_clearances().unwrap(),
        Timestamp::from_seconds(1005),
    )
    .unwrap();
    assert_eq!(partition.ready_rows(), &[row]);
    assert!(partition.cooling_rows().is_empty());
    assert_eq!(controller.jobs(), std::slice::from_ref(&original));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(posts.load(Ordering::SeqCst), 0);
    check_reference_publication(controller, &application, &mut observer);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(posts.load(Ordering::SeqCst), 0);
    drop(observer);
    drop(fault);
    driver.finish().unwrap();
    let mut reopened = SqliteReferenceCache::open(&path).unwrap();
    assert_eq!(
        reopened.load_withdrawal(original.id()).unwrap(),
        Some(committed)
    );
    assert_eq!(
        reopened.load_lifecycle(original.id()).unwrap(),
        Some(newer_lifecycle)
    );
    assert_eq!(
        reopened
            .retained_report(original.request().header().report)
            .unwrap(),
        Some(report)
    );
    assert_eq!(reopened.accepted_history().unwrap(), prior);
    assert_eq!(reopened.queue_jobs().unwrap(), vec![original]);
    drop(reopened);
    std::fs::remove_file(path).unwrap();
}
