// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local controller with one editable production receipt and observable HTTP work.

use super::super::{controller_support, version_lockout, withdrawal_origin};
use super::{ProductionBackend, WithdrawalBackend, WithdrawalClock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use tallyline_app::api::{HttpClient, HttpDriver, SubmissionQueueController};
use tallyline_shared_kernel::api::model::SubmissionMode;
use tallyline_submission::api::CredentialApplication;
use tallyline_submission::api::model::{
    SubmissionJob, SubmissionPauseReason, WithdrawalFailure, WithdrawalSelection,
};
use tokio::sync::oneshot;

pub(super) type CheckReply = oneshot::Sender<SubmissionPauseReason>;

pub(super) struct Scenario {
    driver: HttpDriver,
    client: HttpClient,
    pub(super) calls: Arc<AtomicUsize>,
    pub(super) release: Arc<AtomicBool>,
    pub(super) posts: Arc<AtomicUsize>,
    pub(super) path: std::path::PathBuf,
    pub(super) seconds: Arc<AtomicU64>,
    pub(super) job: SubmissionJob,
    pub(super) selection: WithdrawalSelection,
    pub(super) application: CredentialApplication,
}

impl Scenario {
    pub(super) fn start(
        name: &str,
        refusal: Option<WithdrawalFailure>,
        checks: Option<std::sync::mpsc::Sender<CheckReply>>,
    ) -> Self {
        let calls = Arc::new(AtomicUsize::new(0));
        let posts = Arc::new(AtomicUsize::new(0));
        let seconds = Arc::new(AtomicU64::new(1004));
        let path = std::env::temp_dir().join(format!(
            "tallyline-controller-{name}-{}.db",
            std::process::id()
        ));
        let release = Arc::new(AtomicBool::new(true));
        let backend = WithdrawalBackend {
            base: ProductionBackend {
                posts: Arc::clone(&posts),
                lookups: Arc::new(AtomicUsize::new(0)),
            },
            path: path.clone(),
            calls: Arc::clone(&calls),
            release: Arc::clone(&release),
            refusal,
            quota: std::sync::Mutex::default(),
            checks,
        };
        let (driver, client) =
            HttpDriver::start(move || Ok::<_, ()>(backend)).expect("local driver");
        let origin = withdrawal_origin::accepted(&path);
        drop(origin.store);
        let fixture = controller_support::fixture_with_clock(
            client.clone(),
            SubmissionMode::Production,
            name,
            WithdrawalClock(Arc::clone(&seconds)),
        )
        .expect("validated account");
        let selection = WithdrawalSelection {
            row: origin.receipts[0].row(),
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision: None,
        };
        Self {
            driver,
            client,
            calls,
            release,
            posts,
            path,
            seconds,
            job: origin.job,
            selection,
            application: fixture.application,
        }
    }

    pub(super) fn open(&self, tag: Option<&'static str>) -> SubmissionQueueController {
        controller_support::open_with_build_and_clock(
            &self.path,
            self.client.clone(),
            version_lockout::build(tag).expect("build identity"),
            WithdrawalClock(Arc::clone(&self.seconds)),
            SubmissionMode::Production,
        )
        .expect("open queue")
    }

    pub(super) fn begin(&self, controller: &mut SubmissionQueueController) {
        controller
            .withdraw_selected(
                self.job.id(),
                self.job.revision(),
                self.selection,
                &self.application,
                None,
            )
            .expect("admit removal");
    }

    pub(super) fn finish(self, expected_posts: usize) {
        self.driver.finish().expect("driver stopped");
        assert_eq!(self.calls.load(Ordering::SeqCst), 1);
        assert_eq!(self.posts.load(Ordering::SeqCst), expected_posts);
        std::fs::remove_file(self.path).expect("remove test database");
    }
}
