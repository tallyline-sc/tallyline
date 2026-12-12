// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Withdrawal admission checks the selected token and durable service state before any write.

use super::super::{controller_support, quota, withdrawal_origin};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use tallyline_app::api::{CpuWorker, HttpDriver, SubmissionControlError};
use tallyline_shared_kernel::api::model::{SubmissionMode, Timestamp};
use tallyline_submission::api::model::{ReleaseToken, WithdrawalResponse, WithdrawalSelection};
use tallyline_workflows::api::SubmissionWithdrawalStore;

fn with_origin(
    name: &str,
    prepare: impl FnOnce(&mut withdrawal_origin::Origin),
    check: impl FnOnce(&mut controller_support::Fixture, &mut withdrawal_origin::Origin),
) {
    let (driver, client) = HttpDriver::start(|| {
        Ok::<_, ()>(super::ProductionBackend {
            posts: Arc::new(AtomicUsize::new(0)),
            lookups: Arc::new(AtomicUsize::new(0)),
        })
    })
    .unwrap();
    let path = std::env::temp_dir().join(format!(
        "tallyline-controller-{name}-{}.db",
        std::process::id()
    ));
    let mut origin = withdrawal_origin::accepted(&path);
    prepare(&mut origin);
    let mut fixture = controller_support::fixture_with_clock(
        client,
        SubmissionMode::Production,
        name,
        super::WithdrawalClock(Arc::new(AtomicU64::new(1302))),
    )
    .unwrap();
    check(&mut fixture, &mut origin);
    drop(fixture);
    drop(origin);
    driver.finish().unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_api_3__changed_installation_token_cannot_reuse_a_validation_or_claim_a_row() {
    CpuWorker::start("withdrawal-token", || {
        with_origin(
            "withdrawal-token",
            |_| {},
            |fixture, origin| {
                let withdrawal_origin::Origin {
                    store,
                    job,
                    lifecycle,
                    receipts,
                    ..
                } = origin;
                quota::select_packaged(&mut fixture.application, "dummy-packaged-a").unwrap();
                let changed = ReleaseToken::new("dummy-packaged-b".to_owned()).unwrap();
                let selection = WithdrawalSelection {
                    row: receipts[0].row(),
                    lifecycle_revision: lifecycle.revision(),
                    withdrawal_revision: None,
                };
                let rejected = fixture.controller.withdraw_selected(
                    job.id(),
                    job.revision(),
                    selection,
                    &fixture.application,
                    Some(&changed),
                );
                assert_eq!(rejected, Err(SubmissionControlError::Unavailable));
                assert!(store.load_withdrawal(job.id()).unwrap().is_none());
            },
        );
    })
    .unwrap()
    .finish()
    .unwrap();
}

fn withdraw_all(origin: &mut withdrawal_origin::Origin) {
    let clock = super::WithdrawalClock(Arc::new(AtomicU64::new(1006)));
    let mut withdrawal_revision = None;
    for receipt in &origin.receipts {
        let selection = WithdrawalSelection {
            row: receipt.row(),
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision,
        };
        let claim = origin
            .store
            .claim_withdrawal(&origin.job, selection, Timestamp::from_seconds(1004))
            .unwrap();
        let response =
            WithdrawalResponse::try_removed(claim, receipt.id(), Timestamp::from_seconds(1005))
                .unwrap()
                .complete(&clock);
        withdrawal_revision = Some(
            origin
                .store
                .commit_withdrawal(&response)
                .unwrap()
                .revision(),
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_10__withdrawn_report_cannot_start_an_account_refresh_after_restart() {
    CpuWorker::start("withdrawn-refresh", || {
        with_origin("withdrawn-refresh", withdraw_all, |fixture, origin| {
            let controller = &mut fixture.controller;
            assert_eq!(
                controller.refresh_lifecycle(
                    origin.job.id(),
                    origin.job.revision(),
                    Some(origin.lifecycle.revision()),
                    &fixture.application,
                    None,
                ),
                Err(SubmissionControlError::Conflict)
            );
            controller.tick(&fixture.application, None).unwrap();
            assert_eq!(
                controller.lifecycles(),
                std::slice::from_ref(&origin.lifecycle)
            );
        });
    })
    .unwrap()
    .finish()
    .unwrap();
}
