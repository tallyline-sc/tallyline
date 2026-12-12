// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queue commands retain the reviewed session even across matching account names.

use super::controller_support;
use super::scenario::Scenario;
use crate::Store;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::{CpuWorker, CredentialQueue, SubmissionQueueBridge};
use tallyline_shared_kernel::api::model::{SubmissionMode, Timestamp};
use tallyline_submission::api::model::{
    CredentialCandidate, CredentialValues, Persistence, ReleaseToken, ValidatedAccount,
    WithdrawalFailure, WithdrawalOutcome,
};
use tallyline_ui::api::model::{
    BackgroundEvent, SubmissionControl, SubmissionFeedback, SubmissionUpdate,
};
use tallyline_workflows::api::SubmissionWithdrawalStore;

fn update(
    bridge: &mut SubmissionQueueBridge,
    scenario: &Scenario,
    events: &Receiver<BackgroundEvent>,
) -> Option<Box<SubmissionUpdate>> {
    bridge
        .poll(&scenario.application, None, Timestamp::from_seconds(1004))
        .expect("poll queue");
    let BackgroundEvent::SubmissionUpdated(snapshot) = events.try_recv().ok()? else {
        panic!("expected a submission snapshot");
    };
    Some(snapshot)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_8_r_sub_10__withdrawal_uses_only_the_displayed_session_and_mode() {
    CpuWorker::start("withdrawal-session", || {
        let mut scenario = Scenario::start("withdrawal-session", None, None);
        let id = scenario.job.id();
        let selection = scenario.selection;
        let expected = scenario.job.revision();
        let (commands, incoming) = mpsc::sync_channel(1);
        let (outgoing, events) = mpsc::sync_channel(1);
        let mut bridge = SubmissionQueueBridge::new(scenario.open(None), incoming, outgoing, || {});
        let initial = self::update(&mut bridge, &scenario, &events).expect("initial snapshot");
        let mut session = initial.withdrawals.session.expect("validated");
        let send = |session, mode| {
            commands
                .send(SubmissionControl::Withdraw {
                    id,
                    expected,
                    selection,
                    session,
                    mode,
                })
                .expect("deliver action");
        };
        let mut observer = SqliteReferenceCache::open(&scenario.path).expect("observe claims");
        for (names, mode) in [
            (&["dummy-a"][..], SubmissionMode::Production),
            (&["dummy-b", "dummy-a"][..], SubmissionMode::Production),
            (&[][..], SubmissionMode::DryRun),
        ] {
            send(session, mode);
            for name in names {
                controller_support::validate(&mut scenario.application, name, 1000)
                    .expect("replace session");
            }
            let refused = self::update(&mut bridge, &scenario, &events).expect("rejected action");
            assert!(refused.completed);
            assert_eq!(refused.feedback, Some(SubmissionFeedback::Changed));
            assert!(refused.withdrawals.ledgers.is_empty());
            assert!(
                observer
                    .load_withdrawal(id)
                    .expect("no durable intent")
                    .is_none()
            );
            assert_eq!(scenario.calls.load(Ordering::SeqCst), 0);
            let fresh = refused.withdrawals.session.expect("current session");
            if !names.is_empty() {
                assert_ne!(session, fresh);
            }
            session = fresh;
        }
        scenario.release.store(false, Ordering::SeqCst);
        send(session, SubmissionMode::Production);
        let admitted = self::update(&mut bridge, &scenario, &events).expect("admitted");
        assert!(admitted.completed);
        assert!(admitted.feedback.is_none());
        let pending = &admitted.withdrawals.ledgers[&id];
        assert!(admitted.withdrawals.busy);
        assert!(pending.pending(selection.row).is_some());
        assert_eq!(pending.outcome(selection.row), None);
        scenario.release.store(true, Ordering::SeqCst);
        super::until(|| {
            self::update(&mut bridge, &scenario, &events).is_some_and(|latest| {
                !latest.withdrawals.busy
                    && matches!(
                        latest.withdrawals.ledgers[&id].outcome(selection.row),
                        Some(WithdrawalOutcome::Succeeded(_))
                    )
            })
        });
        assert!(
            observer
                .load_withdrawal(id)
                .expect("read outcome")
                .expect("committed")
                .removed(
                    &scenario.job,
                    pending.pending(selection.row).expect("claim").receipt()
                )
        );
        bridge
            .shutdown(Timestamp::from_seconds(1004))
            .expect("shutdown");
        drop(bridge);
        drop(observer);
        scenario.finish(0);
    })
    .expect("start session test")
    .finish()
    .expect("finish session test");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__a_session_change_invalidates_a_displayed_resume_action_without_another_removal()
 {
    CpuWorker::start("withdrawal-resume", || {
        let mut scenario =
            Scenario::start("withdrawal-resume", Some(WithdrawalFailure::AppToken), None);
        let mut controller = scenario.open(None);
        scenario.begin(&mut controller);
        super::until(|| {
            controller
                .tick(&scenario.application, None)
                .expect("save refusal");
            !controller.withdrawal_busy()
        });
        let (commands, incoming) = mpsc::sync_channel(1);
        let (outgoing, events) = mpsc::sync_channel(1);
        let mut bridge = SubmissionQueueBridge::new(controller, incoming, outgoing, || {});
        let initial = self::update(&mut bridge, &scenario, &events).expect("initial snapshot");
        let [fence] = initial.service_fences.as_slice() else {
            panic!("expected exactly one hold");
        };
        assert_eq!(initial.withdrawals.recoverable, [*fence]);
        let send = |session| {
            commands
                .send(SubmissionControl::AcknowledgeWithdrawal {
                    fence: *fence,
                    expected: scenario.job.revision(),
                    session,
                })
                .expect("deliver action");
        };
        send(initial.withdrawals.session.expect("current session"));
        controller_support::validate(&mut scenario.application, "dummy-a", 1000)
            .expect("replace session");
        let stale = self::update(&mut bridge, &scenario, &events).expect("stale confirmation");
        assert_eq!(stale.feedback, Some(SubmissionFeedback::Changed));
        assert_eq!(stale.service_fences, [*fence]);
        send(stale.withdrawals.session.expect("current session"));
        let confirmed = self::update(&mut bridge, &scenario, &events).expect("fresh confirmation");
        assert!(confirmed.completed);
        assert!(confirmed.feedback.is_none());
        assert!(confirmed.service_fences.is_empty());
        assert!(confirmed.withdrawals.recoverable.is_empty());
        assert_eq!(
            confirmed.withdrawals.ledgers[&scenario.job.id()]
                .operations()
                .len(),
            1
        );
        bridge
            .shutdown(Timestamp::from_seconds(1004))
            .expect("shutdown");
        drop(bridge);
        scenario.finish(0);
    })
    .expect("start resume test")
    .finish()
    .expect("finish resume test");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_api_3__changing_an_unscoped_installation_token_invalidates_a_resume_action() {
    CpuWorker::start("resume-token", || {
        let mut scenario = Scenario::start("resume-token", Some(WithdrawalFailure::AppToken), None);
        let mut controller = scenario.open(None);
        let selection = "dummy-packaged-a";
        let original = ReleaseToken::new(selection.to_owned()).expect("validated token");
        let replacement = ReleaseToken::new("dummy-packaged-b".to_owned()).expect("changed token");
        let mut request = scenario.application.begin(CredentialCandidate::new(
            CredentialValues::new("dummy-key".to_owned(), None).expect("key"),
            Persistence::Session,
        ));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime
            .block_on(request.lookup_token_admission(&mut Store, Some(selection)))
            .expect("unscoped token");
        runtime
            .block_on(scenario.application.accept(
                request,
                Ok(ValidatedAccount::new("dummy-a".to_owned())),
                Timestamp::from_seconds(1000),
                &mut Store,
            ))
            .expect("validate with installation token");
        let id = scenario.job.id();
        let expected = scenario.job.revision();
        controller
            .withdraw_selected(
                id,
                expected,
                scenario.selection,
                &scenario.application,
                Some(&original),
            )
            .expect("begin");
        super::until(|| {
            controller
                .tick(&scenario.application, Some(&original))
                .expect("record refusal");
            !controller.withdrawal_busy()
        });
        let (commands, incoming) = mpsc::sync_channel(1);
        let (outgoing, events) = mpsc::sync_channel(1);
        let mut bridge = SubmissionQueueBridge::new(controller, incoming, outgoing, || {});
        let poll = |bridge: &mut SubmissionQueueBridge, token: &ReleaseToken| {
            bridge
                .poll(
                    &scenario.application,
                    Some(token),
                    Timestamp::from_seconds(1004),
                )
                .expect("poll");
            let BackgroundEvent::SubmissionUpdated(snapshot) =
                events.try_recv().expect("queue event")
            else {
                panic!("expected a queue snapshot");
            };
            snapshot
        };
        let initial = poll(&mut bridge, &original);
        let fence = initial.service_fences[0];
        let session = initial.withdrawals.session.expect("current session");
        assert_eq!(initial.withdrawals.recoverable, [fence]);
        commands
            .send(SubmissionControl::AcknowledgeWithdrawal {
                fence,
                expected,
                session,
            })
            .expect("acknowledge");
        let changed = poll(&mut bridge, &replacement);
        assert_eq!(changed.feedback, Some(SubmissionFeedback::Changed));
        assert_eq!(changed.service_fences, [fence]);
        assert!(changed.withdrawals.recoverable.is_empty());
        assert_eq!(changed.withdrawals.session, None);
        let restored = poll(&mut bridge, &original);
        assert_ne!(restored.withdrawals.session, Some(session));
        assert_eq!(restored.withdrawals.recoverable, [fence]);
        bridge
            .shutdown(Timestamp::from_seconds(1004))
            .expect("shutdown");
        drop(bridge);
        scenario.finish(0);
    })
    .expect("start worker")
    .finish()
    .expect("finish worker");
}
