// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Committed row removal results, focus and explicit recovery in the queue.

use super::super::{scaled, symbol_paint};
use egui::accesskit::Live;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_egui::{Theme, symbols};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{SubmissionMode, Timestamp};
use tallyline_submission::api::model::{PayloadHash, SubmissionResult};
use tallyline_submission::api::model::{
    SubmissionLifecycle, SubmissionWithdrawal, WithdrawalAccountCheck, WithdrawalAcknowledgement,
    WithdrawalFailure, WithdrawalRecovery, WithdrawalResponse,
};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{QueueCommand, SubmissionQueue, WithdrawalSnapshot};

pub(super) fn german_row(id: &str) -> Option<String> {
    use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
    let resource =
        FluentResource::try_new(include_str!("../../languages/de-DE/queue.ftl").to_owned()).ok()?;
    let mut bundle = FluentBundle::new(vec!["de-DE".parse().ok()?]);
    bundle.set_use_isolating(false);
    bundle.add_resource(resource).ok()?;
    let mut args = FluentArgs::new();
    args.set("job", "9");
    args.set("row", "1");
    let mut errors = Vec::new();
    let value = bundle.format_pattern(bundle.get_message(id)?.value()?, Some(&args), &mut errors);
    errors.is_empty().then(|| value.into_owned())
}

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(180)
    }
}

fn snapshot(source: &SubmissionLifecycle, ledger: SubmissionWithdrawal) -> WithdrawalSnapshot {
    let busy = ledger
        .operations()
        .iter()
        .any(|entry| entry.outcome().is_none());
    WithdrawalSnapshot {
        session: Some(5),
        recoverable: Vec::new(),
        busy,
        ledgers: [(source.job(), ledger)].into(),
    }
}

fn queue(source: &SubmissionLifecycle, ledger: SubmissionWithdrawal) -> SubmissionQueue {
    let mut queue = SubmissionQueue::default();
    queue.received(vec![source.source().clone()]);
    queue.received_schedule_time(Fixed.now());
    queue.received_lifecycle_account(Some(source.source().request().header().account.clone()));
    assert!(queue.received_lifecycle(source.clone()));
    queue.received_service_fences(ledger.service_fences().collect());
    queue.received_withdrawals(self::snapshot(source, ledger));
    queue
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16_r_ui_17a_q_tree__a_pending_removal_becomes_a_persistent_live_status() {
    let (_, source) = super::editable(9).expect("committed editable evidence");
    let receipt = &source.receipts()[0];
    let (pending, claim) = SubmissionWithdrawal::default()
        .claim(&source, receipt.row(), Fixed.now())
        .expect("admitted");
    let result = WithdrawalResponse::try_removed(claim, receipt.id(), Fixed.now())
        .expect("positive removal");
    let saved = pending
        .completed(&result.complete(&Fixed))
        .expect("committed");
    let button = self::german_row("queue-withdraw-row").expect("German button");
    let waiting = self::german_row("queue-withdrawing").expect("German waiting");
    let removed = self::german_row("queue-withdrawn").expect("German removed");
    for (catalogue, button, waiting, removed) in [
        (
            Catalogue::english().expect("English messages"),
            "Withdraw row 1 from submission 9 at UEX",
            "Withdrawing row 1 of submission 9…",
            "Row 1 of submission 9 withdrawn at UEX.",
        ),
        (
            Catalogue::german().expect("German messages"),
            button.as_str(),
            waiting.as_str(),
            removed.as_str(),
        ),
    ] {
        for theme in [Theme::Light, Theme::Dark, Theme::HighContrast] {
            let mut harness = scaled::draw(
                self::queue(&source, pending.clone()),
                catalogue.clone(),
                theme,
                2.0,
            )
            .expect("draw queue");
            harness.run();
            let panel = harness.ctx.global_style().visuals.panel_fill;
            scaled::text(&harness, waiting, panel, theme).unwrap();
            let (icon, tone) =
                symbol_paint::find(harness.output(), symbols::CLOCK_DOWN).expect("pending status");
            assert_eq!(Some(tone), theme.palette().color("info-fg"));
            assert!(harness.ctx.content_rect().contains_rect(icon));
            let notice = harness
                .get_by_role_and_label(egui::Role::Label, waiting)
                .accesskit_node();
            let id = notice.id();
            assert_eq!(notice.live(), Live::Polite);
            assert!(
                harness
                    .get_by_role_and_label(egui::Role::Button, button)
                    .accesskit_node()
                    .is_disabled()
            );
            harness
                .state_mut()
                .0
                .received_withdrawals(self::snapshot(&source, saved.clone()));
            harness.run();
            for _ in 0..2 {
                let notice = harness
                    .get_by_role_and_label(egui::Role::Label, removed)
                    .accesskit_node();
                assert_eq!(notice.live(), Live::Polite);
                assert_eq!(notice.id(), id);
                scaled::text(&harness, removed, panel, theme).unwrap();
                let (icon, tone) = symbol_paint::find(harness.output(), symbols::FILE_MINUS)
                    .expect("committed status");
                assert_eq!(Some(tone), theme.palette().color("neutral-fg"));
                assert!(harness.ctx.content_rect().contains_rect(icon));
                assert!(harness.query_by_label(button).is_none());
                assert!(!harness.state().0.can_refresh_lifecycle(source.job()));
                assert!(harness.state().1.is_empty());
                harness.step();
            }
        }
    }
}

fn failed(source: &SubmissionLifecycle, reason: WithdrawalFailure) -> Option<SubmissionWithdrawal> {
    let (ledger, claim) = SubmissionWithdrawal::default()
        .claim(source, source.receipts().first()?.row(), Fixed.now())
        .ok()?;
    ledger
        .completed(&WithdrawalResponse::failed(claim, reason).complete(&Fixed))
        .ok()
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16_r_ui_17a_q_tree__failure_preserves_uncertainty_and_retry_is_explicit() {
    let (_, source) = super::editable(9).expect("committed editable evidence");
    let retry = "Retry withdrawal of row 1 from submission 9 at UEX";
    let action = "Withdraw row 1 from submission 9 at UEX";
    for (failure, message) in [
        (
            WithdrawalFailure::NotFound,
            "UEX could not find row 1 of submission 9. Withdrawal is unconfirmed.",
        ),
        (
            WithdrawalFailure::RateLimited,
            "UEX limited requests. Withdrawal failed for row 1 of submission 9.",
        ),
        (
            WithdrawalFailure::Consolidated,
            "UEX consolidated row 1 of submission 9. It can no longer be withdrawn.",
        ),
        (
            WithdrawalFailure::Interrupted,
            "Withdrawal of row 1 from submission 9 was interrupted. Check UEX before retrying.",
        ),
        (
            WithdrawalFailure::Uncertain,
            "The outcome of withdrawing row 1 from submission 9 is unknown. Check UEX before retrying.",
        ),
    ] {
        let saved = self::failed(&source, failure).expect("persist failure");
        let revision = saved.revision();
        let mut harness = super::drawn(
            self::queue(&source, saved),
            Catalogue::english().expect("English messages"),
        )
        .expect("draw history");
        harness.run();
        assert_eq!(
            harness
                .get_by_role_and_label(egui::Role::Label, message)
                .accesskit_node()
                .live(),
            Live::Polite
        );
        assert!(harness.query_by_label(action).is_none());
        assert!(harness.state().1.is_empty());
        if failure == WithdrawalFailure::Consolidated {
            assert!(harness.query_by_label(retry).is_none());
            assert!(harness.query_by_label("Editable at UEX").is_none());
            continue;
        }
        let button = harness.get_by_role_and_label(egui::Role::Button, retry);
        assert!(!button.accesskit_node().is_disabled());
        button.click();
        harness.run();
        let [QueueCommand::Withdraw { id, selection, .. }] = harness.state().1.as_slice() else {
            panic!("expected exactly one explicit retry");
        };
        assert_eq!(*id, source.job());
        assert_eq!(selection.withdrawal_revision, Some(revision));
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16__account_recovery_keeps_the_refusal_without_a_stale_request() {
    let (_, source) = super::editable(9).expect("committed editable evidence");
    let refused = self::failed(&source, WithdrawalFailure::CheckAccount).expect("account refusal");
    let initial = refused.service_fences().next().expect("check requested");
    let verified = refused
        .recover(
            initial,
            WithdrawalRecovery::Check(WithdrawalAccountCheck::Verified(Timestamp::from_seconds(
                185,
            ))),
        )
        .expect("account verified");
    let fence = verified
        .service_fences()
        .next()
        .expect("awaiting confirmation");
    let resumed = verified
        .recover(
            fence,
            WithdrawalRecovery::Acknowledge(WithdrawalAcknowledgement::Confirmed),
        )
        .expect("explicit confirmation");
    let reason = self::german_row("queue-withdrawal-check-account").expect("German reason");
    let status = self::german_row("queue-resume-verified").expect("German status");
    for (catalogue, reason, status) in [
        (
            Catalogue::english().expect("English messages"),
            "UEX requested an account check when it refused withdrawal of row 1 from submission 9.",
            "Account verified for row 1 of submission 9.",
        ),
        (
            Catalogue::german().expect("German messages"),
            reason.as_str(),
            status.as_str(),
        ),
    ] {
        let mut state = self::queue(&source, verified.clone());
        let mut projection = self::snapshot(&source, verified.clone());
        projection.recoverable.push(fence);
        state.received_withdrawals(projection);
        let mut harness = super::drawn(state, catalogue).expect("draw held queue");
        harness.run();
        harness.get_by_label(status);
        let initial_id = harness.get_by_label(reason).accesskit_node().id();
        let state = &mut harness.state_mut().0;
        state.received_withdrawals(self::snapshot(&source, resumed.clone()));
        state.received_service_fences(Vec::new());
        harness.run();
        assert!(harness.query_by_label(status).is_none());
        assert_eq!(
            harness.get_by_label(reason).accesskit_node().id(),
            initial_id
        );
        assert!(harness.state().1.is_empty());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_ui_16__a_withdrawal_hold_needs_its_own_explicit_release() {
    let (_, source) = super::editable(9).expect("committed editable evidence");
    let retry = "Retry withdrawal of row 1 from submission 9 at UEX";
    let label = "Resume the queue after checking the app token for row 1 of submission 9";
    let ledger = self::failed(&source, WithdrawalFailure::AppToken).expect("retained refusal");
    let fence = ledger.service_fences().next().expect("token hold");
    assert!(source.source().revision() >= fence.source_revision());
    let mut state = self::queue(&source, ledger.clone());
    let mut projection = self::snapshot(&source, ledger);
    projection.recoverable.push(fence);
    state.received_withdrawals(projection);
    state.received_lifecycle_account(Some("different".to_owned()));
    let mut harness =
        super::drawn(state, Catalogue::english().expect("English messages")).expect("draw history");
    harness.run();
    harness
        .get_by_label("Submissions are paused. Resuming the queue will not repeat the withdrawal.");
    assert!(harness.get_by_label(retry).accesskit_node().is_disabled());
    assert!(harness.get_by_label(label).accesskit_node().is_disabled());
    harness
        .state_mut()
        .0
        .received_lifecycle_account(Some(source.source().request().header().account.clone()));
    harness.run();
    assert!(harness.state().1.is_empty());
    let button = harness.get_by_role_and_label(egui::Role::Button, label);
    assert!(!button.accesskit_node().is_disabled());
    button.focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().1,
        [QueueCommand::AcknowledgeWithdrawal {
            fence,
            expected_revision: source.source().revision(),
            session: 5,
        }]
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16__a_send_disables_the_withdrawal_until_the_job_completes() {
    let (_, source) = super::editable(9).expect("committed editable evidence");
    let mut state = self::queue(&source, SubmissionWithdrawal::default());
    let sending = super::super::queued(10, SubmissionMode::DryRun)
        .expect("queued")
        .begin(Fixed.now(), PayloadHash::new([2; 32]))
        .expect("sending");
    state.received(vec![sending.clone()]);
    let mut harness =
        super::drawn(state, Catalogue::english().expect("English messages")).expect("draw queue");
    let label = "Withdraw row 1 from submission 9 at UEX";
    harness.run();
    let button = harness.get_by_role_and_label(egui::Role::Button, label);
    assert!(button.accesskit_node().is_disabled());
    button.click();
    harness.run();
    assert!(harness.state().1.is_empty());
    let sent = sending
        .complete(
            SubmissionResult::DryRunSucceeded,
            Timestamp::from_seconds(181),
        )
        .expect("sent");
    harness.state_mut().0.received(vec![sent]);
    harness.run();
    assert!(!harness.get_by_label(label).accesskit_node().is_disabled());
    assert!(harness.state().1.is_empty());
}
