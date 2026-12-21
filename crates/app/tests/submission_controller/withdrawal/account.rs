// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Key-only recovery with a held response and an observable local commit failure.

use super::super::controller_support;
use super::scenario::{CheckReply, Scenario};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use tallyline_app::api::{
    CpuWorker, CredentialQueue, SubmissionControlError, SubmissionQueueBridge,
    SubmissionQueueController,
};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    SubmissionPauseReason, SubmissionRepositoryError, WithdrawalAccountCheck, WithdrawalFailure,
};
use tallyline_ui::api::model::{BackgroundEvent, SubmissionControl};

fn await_check(
    scenario: &Scenario,
    controller: &mut SubmissionQueueController,
    reads: &mpsc::Receiver<CheckReply>,
) -> CheckReply {
    let mut reply = None;
    super::until(|| {
        controller
            .tick(&scenario.application, None)
            .expect("advance account check");
        reply = reads.try_recv().ok();
        reply.is_some()
    });
    reply.expect("key read")
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_nf_11__a_key_read_needs_a_saved_refusal_and_retries_only_the_save() {
    CpuWorker::start("withdrawal-key", || {
        let (send, reads) = mpsc::channel();
        let scenario = Scenario::start(
            "withdrawal-key",
            Some(WithdrawalFailure::CheckAccount),
            Some(send),
        );
        let mut controller = scenario.open(None);
        scenario.begin(&mut controller);
        let fault = super::prevent_save(&scenario.path);
        super::until(|| {
            controller
                .tick(&scenario.application, None)
                .expect("poll removal");
            controller.withdrawal_failure().is_some()
        });
        assert!(reads.try_recv().is_err());
        assert!(
            controller
                .service_fences()
                .expect("uncommitted refusal")
                .is_empty()
        );
        fault
            .execute_batch("DROP TRIGGER refuse_withdrawal")
            .expect("allow refusal");
        drop(fault);
        let reply = await_check(&scenario, &mut controller, &reads);
        let hold = controller.service_fences().expect("durable hold")[0];
        assert!(
            controller
                .acknowledge_withdrawal(hold, &scenario.application, None)
                .is_err()
        );
        let fault = super::prevent_save(&scenario.path);
        reply
            .send(SubmissionPauseReason::KeyChecked)
            .expect("deliver answer");
        let unavailable =
            SubmissionControlError::Repository(SubmissionRepositoryError::Unavailable);
        super::until(|| controller.tick(&scenario.application, None) == Err(unavailable.clone()));
        scenario.seconds.store(2000, Ordering::SeqCst);
        for _ in 0..5 {
            assert_eq!(
                controller.tick(&scenario.application, None),
                Err(unavailable.clone())
            );
        }
        assert_eq!(
            controller.service_fences().expect("held on save failure"),
            [hold]
        );
        fault
            .execute_batch("DROP TRIGGER refuse_withdrawal")
            .expect("allow evidence");
        drop(fault);
        controller
            .tick(&scenario.application, None)
            .expect("save original answer");
        let verified = controller.service_fences().expect("still paused")[0];
        assert_ne!(verified, hold);
        controller.shutdown().expect("shutdown");
        drop(controller);
        let mut restarted = scenario.open(None);
        let history = restarted
            .withdrawal(scenario.job.id())
            .expect("restored ledger");
        assert_eq!(
            history.operations()[0].account_check(),
            Some(WithdrawalAccountCheck::Verified(Timestamp::from_seconds(
                1004
            )))
        );
        assert!(
            restarted
                .acknowledge_withdrawal(hold, &scenario.application, None)
                .is_err()
        );
        restarted
            .acknowledge_withdrawal(verified, &scenario.application, None)
            .expect("explicit decision");
        assert!(restarted.service_fences().expect("resumed").is_empty());
        assert!(reads.try_recv().is_err());
        restarted.shutdown().expect("shutdown");
        drop(restarted);
        scenario.finish(0);
    })
    .expect("start key test")
    .finish()
    .expect("finish key test");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__a_replaced_validation_discards_even_a_matching_late_check() {
    CpuWorker::start("withdrawal-changed", || {
        let (send, reads) = mpsc::channel();
        let mut scenario = Scenario::start(
            "withdrawal-changed",
            Some(WithdrawalFailure::CheckAccount),
            Some(send),
        );
        let mut controller = scenario.open(None);
        scenario.begin(&mut controller);
        let old = await_check(&scenario, &mut controller, &reads);
        let hold = controller.service_fences().expect("pending check")[0];
        controller_support::validate(&mut scenario.application, "dummy-b", 1004)
            .expect("switch account");
        controller_support::validate(&mut scenario.application, "dummy-a", 1004)
            .expect("return to original account");
        old.send(SubmissionPauseReason::KeyChecked)
            .expect("late result");
        let mut current = None;
        super::until(|| {
            controller
                .tick(&scenario.application, None)
                .expect("poll key check");
            assert_eq!(
                controller.service_fences().expect("unverified account"),
                [hold]
            );
            current = reads.try_recv().ok();
            current.is_some()
        });
        current
            .expect("fresh check")
            .send(SubmissionPauseReason::KeyChecked)
            .expect("current result");
        super::until(|| {
            controller
                .tick(&scenario.application, None)
                .expect("save current check");
            controller.service_fences().expect("current hold") != [hold]
        });
        let verified = controller.service_fences().expect("needs confirmation")[0];
        controller
            .acknowledge_withdrawal(verified, &scenario.application, None)
            .expect("confirm current verification");
        assert!(reads.try_recv().is_err());
        controller.shutdown().expect("shutdown");
        drop(controller);
        scenario.finish(0);
    })
    .expect("start account switch test")
    .finish()
    .expect("finish account switch test");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_sub_12__a_rejected_key_needs_a_later_validation_of_the_original_account() {
    CpuWorker::start("withdrawal-rejected", || {
        let (send, reads) = mpsc::channel();
        let mut scenario = Scenario::start(
            "withdrawal-rejected",
            Some(WithdrawalFailure::CheckAccount),
            Some(send),
        );
        let mut controller = scenario.open(None);
        scenario.begin(&mut controller);
        let reply = await_check(&scenario, &mut controller, &reads);
        let hold = controller.service_fences().expect("pending check")[0];
        reply
            .send(SubmissionPauseReason::Reauthenticate)
            .expect("refuse key");
        super::until(|| {
            controller
                .tick(&scenario.application, None)
                .expect("record refusal");
            controller.service_fences().expect("rejected key") != [hold]
        });
        let rejected = controller.service_fences().expect("needs authentication")[0];
        assert!(
            controller
                .acknowledge_withdrawal(rejected, &scenario.application, None)
                .is_err()
        );
        controller.shutdown().expect("stop on refusal");
        drop(controller);

        let mut restarted = scenario.open(None);
        controller_support::validate(&mut scenario.application, "dummy-b", 1005)
            .expect("other user");
        scenario.seconds.store(1005, Ordering::SeqCst);
        assert!(
            restarted
                .acknowledge_withdrawal(rejected, &scenario.application, None)
                .is_err()
        );
        controller_support::validate(&mut scenario.application, "dummy-a", 1006)
            .expect("original user");
        assert!(
            restarted
                .acknowledge_withdrawal(rejected, &scenario.application, None)
                .is_err()
        );
        let (commands, incoming) = mpsc::sync_channel(1);
        let (outgoing, events) = mpsc::sync_channel(1);
        let mut bridge = SubmissionQueueBridge::new(restarted, incoming, outgoing, || {});
        let poll = |bridge: &mut SubmissionQueueBridge| {
            let at = Timestamp::from_seconds(scenario.seconds.load(Ordering::SeqCst));
            bridge
                .poll(&scenario.application, None, at)
                .expect("advance queue");
            let BackgroundEvent::SubmissionUpdated(snapshot) =
                events.try_recv().expect("updated release eligibility")
            else {
                panic!("expected a submission snapshot");
            };
            snapshot
        };
        let early = poll(&mut bridge);
        assert!(early.withdrawals.recoverable.is_empty());
        scenario.seconds.store(1006, Ordering::SeqCst);
        let ready = poll(&mut bridge);
        assert_eq!(ready.service_fences, [rejected]);
        assert_eq!(ready.withdrawals.recoverable, [rejected]);
        commands
            .send(SubmissionControl::AcknowledgeWithdrawal {
                fence: rejected,
                expected: scenario.job.revision(),
                session: ready.withdrawals.session.expect("current session"),
            })
            .expect("resume");
        let resumed = poll(&mut bridge);
        assert!(resumed.completed);
        assert!(resumed.service_fences.is_empty());
        assert!(resumed.withdrawals.recoverable.is_empty());
        assert!(reads.try_recv().is_err());
        bridge
            .shutdown(Timestamp::from_seconds(1006))
            .expect("shutdown");
        drop(bridge);
        scenario.finish(0);
    })
    .expect("start refusal test")
    .finish()
    .expect("finish refusal test");
}
