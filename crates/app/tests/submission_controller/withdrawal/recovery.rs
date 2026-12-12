// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit recovery of refused removals against compiled release identity.

use super::scenario::Scenario;
use std::sync::atomic::Ordering;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::CpuWorker;
use tallyline_shared_kernel::api::model::SubmissionMode;
use tallyline_submission::api::SubmissionServiceFenceRepository;
use tallyline_submission::api::model::WithdrawalFailure;
use tallyline_workflows::api::SubmissionWithdrawalStore;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_api_7__only_a_newer_release_and_an_explicit_action_lift_a_removal_lockout() {
    CpuWorker::start("withdrawal-version", || {
        for (original, current, permitted) in [
            (Some("v1.2.0"), Some("v1.2.0"), false),
            (Some("v1.2.0"), Some("v1.1.9"), false),
            (Some("v1.2.0"), None, false),
            (None, Some("v1.2.1"), false),
            (Some("v1.2.0"), Some("v1.2.1"), true),
        ] {
            check_recovery(original, current, permitted);
        }
    })
    .expect("start version check")
    .finish()
    .expect("version check");
}

fn check_recovery(original: Option<&'static str>, current: Option<&'static str>, permitted: bool) {
    let scenario = Scenario::start(
        "withdrawal-version",
        Some(WithdrawalFailure::UpdateRequired(None)),
        None,
    );
    let mut controller = scenario.open(original);
    scenario.begin(&mut controller);
    super::until(|| {
        controller
            .tick(&scenario.application, None)
            .expect("save refusal");
        !controller.withdrawal_busy()
    });
    let fence = controller.service_fences().expect("version lockout")[0];
    controller.shutdown().expect("first shutdown");
    drop(controller);
    let mut restarted = scenario.open(current);
    assert_eq!(
        restarted.service_fences().expect("persistent hold"),
        [fence]
    );
    assert_eq!(
        restarted
            .acknowledge_withdrawal(fence, &scenario.application, None)
            .is_ok(),
        permitted,
        "original {original:?}, current {current:?}"
    );
    restarted.shutdown().expect("second shutdown");
    drop(restarted);
    let mut store = SqliteReferenceCache::open(&scenario.path).expect("durable recovery");
    assert_eq!(
        store.service_fences().expect("recovery state").is_empty(),
        permitted
    );
    let retained = store
        .load_withdrawal(scenario.job.id())
        .expect("stored ledger")
        .expect("history");
    assert_eq!(retained.operations().len(), 1);
    assert_eq!(
        retained.operations()[0].acknowledgement().is_some(),
        permitted
    );
    drop(store);
    scenario.finish(0);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_nf_11__a_removal_holds_dispatch_until_its_outcome_is_durable() {
    CpuWorker::start("withdrawal-dispatch", || {
        for reserved in [false, true] {
            check_dispatch(reserved, Some(WithdrawalFailure::UpdateRequired(None)));
            check_dispatch(reserved, None);
        }
    })
    .expect("start dispatch check")
    .finish()
    .expect("dispatch check");
}

fn check_dispatch(reserved: bool, refusal: Option<WithdrawalFailure>) {
    use tallyline_submission::api::SubmissionJobRepository;
    use tallyline_submission::api::model::JobPhase;

    let scenario = Scenario::start("withdrawal-dispatch", refusal, None);
    let mut controller = scenario.open(None);
    let application = &scenario.application;
    let path = &scenario.path;
    let other = super::super::account_receipt::unrelated_draft(path).expect("other terminal");
    let queued = controller
        .release_manual(
            other.id(),
            other.version(),
            SubmissionMode::Production,
            application,
        )
        .expect("separate release")
        .job()
        .id();
    if reserved {
        controller
            .tick(application, None)
            .expect("reserve POST slot");
    }
    scenario.begin(&mut controller);
    let fault = super::prevent_save(path);
    super::until(|| {
        controller.tick(application, None).expect("poll removal");
        controller.withdrawal_failure().is_some()
    });
    let mut observer = SqliteReferenceCache::open(path).expect("observe queue");
    for _ in 0..50 {
        controller
            .tick(application, None)
            .expect("retry local save");
    }
    let pending = observer
        .load(queued)
        .expect("read job")
        .expect("queued job");
    assert_eq!(pending.phase(), JobPhase::Queued);
    assert!(pending.attempts().is_empty());
    assert_eq!(scenario.posts.load(Ordering::SeqCst), 0);
    fault
        .execute_batch("DROP TRIGGER refuse_withdrawal")
        .expect("allow local save");
    drop(fault);
    super::until(|| {
        controller.tick(application, None).expect("commit removal");
        !controller.withdrawal_busy()
    });
    if refusal.is_some() {
        for _ in 0..50 {
            controller.tick(application, None).expect("retained hold");
        }
        assert_eq!(observer.load(queued).expect("unchanged job"), Some(pending));
        assert_eq!(scenario.posts.load(Ordering::SeqCst), 0);
        assert_eq!(controller.service_fences().expect("hold").len(), 1);
    } else {
        super::until(|| {
            controller.tick(application, None).expect("resume dispatch");
            controller
                .jobs()
                .iter()
                .any(|job| job.id() == queued && job.phase() == JobPhase::Succeeded)
        });
        assert_eq!(scenario.posts.load(Ordering::SeqCst), 1);
    }
    controller.shutdown().expect("shutdown");
    drop(controller);
    drop(observer);
    scenario.finish(usize::from(refusal.is_none()));
}
