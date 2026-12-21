// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A token quota must leave later tokenless account checks runnable.

use super::super::quota::VerifiedClock;
use super::super::recovery::RecoveryBackend;
use super::super::support::Fixed;
use super::super::{account_receipt, controller_support};
use super::{Backend, ReadReply};
use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_uex::api::model::ServerTimeTracker;
use tallyline_app::api::{self, CpuWorker, HttpDriver};
use tallyline_reporting::api::model::Report;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{SubmissionMode, Timestamp};
use tallyline_submission::api::model::{
    JobPhase, PayloadHash, ServerTimeEstimate, SubmissionAccountCheck, SubmissionCommand,
    SubmissionJob, SubmissionPauseReason, SubmissionResult, TokenQuotaObservation, TokenQuotaReset,
    UexErrorCode,
};
use tallyline_submission::api::{SubmissionJobRepository, SubmissionQuotaRepository};

fn refuse(
    store: &mut SqliteReferenceCache,
    job: &SubmissionJob,
    status: &str,
    reason: SubmissionPauseReason,
    check: SubmissionAccountCheck,
) -> io::Result<SubmissionJob> {
    let code =
        UexErrorCode::new(status.to_owned()).ok_or_else(|| super::error("invalid fixture code"))?;
    let sending = job
        .apply(SubmissionCommand::Begin {
            at: Fixed.now(),
            payload_hash: PayloadHash::new([8; 32]),
            date_added: job.request().header().observed_at,
        })
        .map_err(super::error)?;
    store.save(&sending).map_err(super::error)?;
    let refused = sending
        .state()
        .apply(SubmissionCommand::Complete {
            at: Fixed.now(),
            result: SubmissionResult::AccountRefusal {
                code: Some(code.clone()),
                http_status: 403,
                reason,
                check,
                outcome: Box::new(SubmissionResult::NeedsOutcomeCheck {
                    code,
                    http_status: 403,
                }),
            },
        })
        .map_err(super::error)?;
    store.save(&refused).map_err(super::error)?;
    Ok(refused.into_state())
}

fn seed(fixture: &mut controller_support::Fixture) -> io::Result<(SubmissionJob, SubmissionJob)> {
    let mut release = |report: &Report| {
        fixture
            .controller
            .release_manual(
                report.id(),
                report.version(),
                SubmissionMode::Production,
                &fixture.application,
            )
            .map_err(super::error)
    };
    let first = release(&fixture.report)?;
    let second = release(&account_receipt::unrelated_draft(&fixture.path)?)?;
    fixture.controller.shutdown().map_err(super::error)?;
    let mut store = SqliteReferenceCache::open(&fixture.path).map_err(super::error)?;
    let held = refuse(
        &mut store,
        first.job(),
        "no_api_found",
        SubmissionPauseReason::AppToken,
        SubmissionAccountCheck::NotRequired,
    )?;
    let acknowledged = held.apply(SubmissionCommand::Retry).map_err(super::error)?;
    store.save(&acknowledged).map_err(super::error)?;
    let pending = refuse(
        &mut store,
        second.job(),
        "user_not_verified",
        SubmissionPauseReason::KeyCheckUnavailable,
        SubmissionAccountCheck::Pending,
    )?;
    store
        .record_authenticated_quota(TokenQuotaObservation::new(
            None,
            Some(TokenQuotaReset::new(
                Timestamp::from_seconds(1010),
                Some(Fixed.now()),
            )),
        ))
        .map_err(super::error)?;
    Ok((acknowledged.into_state(), pending))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11_r_api_3__receipt_quota_allows_a_later_account_check() -> io::Result<()> {
    CpuWorker::start("tallyline-quota-recheck", || {
        let posts = Arc::new(AtomicUsize::new(0));
        let checks = Arc::new(AtomicUsize::new(0));
        let receipts = Arc::new(AtomicUsize::new(0));
        let backend = Backend {
            inner: RecoveryBackend {
                posts: Arc::clone(&posts),
                result: SubmissionResult::Unknown,
            },
            started: Arc::default(),
            reply: ReadReply::Quota {
                accounts: Arc::clone(&checks),
                receipts: Arc::clone(&receipts),
            },
        };
        let tick = Arc::new(AtomicU64::new(0));
        let tracker = ServerTimeTracker::from_estimate(
            Arc::new(VerifiedClock {
                wall: Arc::new(AtomicU64::new(1_000_000)),
                tick: Arc::clone(&tick),
            }),
            ServerTimeEstimate::new(Fixed.now(), Duration::ZERO),
        );
        let (driver, client) =
            HttpDriver::start_with_server_time(move || Ok::<_, ()>(backend), tracker)?;
        let mut fixture = controller_support::fixture(
            client.clone(),
            SubmissionMode::Production,
            "quota-recheck",
        )
        .map_err(super::error)?;
        let (receipt, pending) = seed(&mut fixture)?;
        drop(fixture.controller);
        let mut controller = controller_support::open_with_build_information(
            &fixture.path,
            client,
            api::compiled_build_information().map_err(super::error)?,
        )
        .map_err(super::error)?;
        assert_eq!(
            controller
                .authenticated_quotas()
                .map_err(super::error)?
                .len(),
            1
        );
        assert_eq!(controller.jobs().first(), Some(&receipt));
        assert_eq!(controller.jobs().last(), Some(&pending));
        let expected = pending
            .resolve_account_check(SubmissionPauseReason::KeyChecked)
            .map_err(super::error)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while controller.jobs().last() != Some(&expected) {
            controller
                .tick(&fixture.application, None)
                .map_err(super::error)?;
            assert!(
                Instant::now() < deadline,
                "tokenless account check did not complete"
            );
            thread::yield_now();
        }
        tick.store(9_999, Ordering::SeqCst);
        controller
            .tick(&fixture.application, None)
            .map_err(super::error)?;
        assert_eq!(receipts.load(Ordering::SeqCst), 0);
        tick.store(10_000, Ordering::SeqCst);
        while receipts.load(Ordering::SeqCst) != 2 {
            controller
                .tick(&fixture.application, None)
                .map_err(super::error)?;
            assert!(
                Instant::now() < deadline,
                "both blocked checks must resume at the quota reset"
            );
            thread::yield_now();
        }
        assert!(
            controller
                .authenticated_quotas()
                .map_err(super::error)?
                .is_empty()
        );
        controller.shutdown().map_err(super::error)?;
        drop(controller);
        driver.finish()?;
        let mut store = SqliteReferenceCache::open(&fixture.path).map_err(super::error)?;
        let first = store.load(receipt.id()).map_err(super::error)?;
        let restored = store.load(pending.id()).map_err(super::error)?;
        drop(store);
        fs::remove_file(fixture.path)?;
        assert_eq!(first.as_ref(), Some(&receipt));
        assert_eq!(expected.phase(), JobPhase::Held);
        assert_eq!(restored.as_ref(), Some(&expected));
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        assert_eq!(posts.load(Ordering::SeqCst), 0);
        Ok(())
    })?
    .finish()?
}
