// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-row actions bound to the displayed production evidence and account session.

use super::{JobId, QueueCommand, SubmissionQueue};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::shell_metrics as metrics;
use std::collections::BTreeMap;
use tallyline_egui::symbols::{self, Symbol};
use tallyline_shared_kernel::api::model::SubmissionMode;
use tallyline_submission::api::model::{
    SubmissionLifecycle, SubmissionServiceFence, SubmissionWithdrawal, UexLifecycleObservation,
    WithdrawalAccountCheck, WithdrawalFailure, WithdrawalOutcome, WithdrawalSelection,
};

/// Committed row operations and passive readiness without credentials.
#[derive(Clone, Debug, Default)]
pub struct WithdrawalSnapshot {
    /// Current validated session revision, absent without fresh validation.
    pub session: Option<u64>,
    /// An admitted withdrawal is awaiting a response or durable completion.
    pub busy: bool,
    /// Exact service holds that the current account and release can acknowledge.
    pub recoverable: Vec<SubmissionServiceFence>,
    /// Independently versioned ledgers keyed by immutable submission identity.
    pub ledgers: BTreeMap<JobId, SubmissionWithdrawal>,
}

impl SubmissionQueue {
    /// Applies a committed withdrawal view from the session owner.
    pub fn received_withdrawals(&mut self, snapshot: WithdrawalSnapshot) {
        self.clearances = snapshot
            .ledgers
            .values()
            .flat_map(SubmissionWithdrawal::clearances)
            .collect();
        self.withdrawals = snapshot;
    }
}

fn button(
    ui: &mut egui::Ui,
    identity: egui::Id,
    enabled: bool,
    symbol: Symbol,
    label: &str,
) -> bool {
    let response = ui
        .scope_builder(egui::UiBuilder::new().scope_id(identity), |ui| {
            ui.add_enabled(
                enabled,
                egui::Button::new((
                    symbol.atom(metrics::ICON),
                    tallyline_egui::button_text(label),
                ))
                .wrap()
                .min_size(egui::vec2(metrics::CONTROL, metrics::CONTROL)),
            )
        })
        .inner;
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label));
    crate::control_focus::retain(ui, &response);
    response.clicked()
}

pub(super) fn show_hold(
    ui: &mut egui::Ui,
    queue: &SubmissionQueue,
    fence: SubmissionServiceFence,
    catalogue: &Catalogue,
) -> Option<QueueCommand> {
    ui.label(catalogue.label(Message::QueueWithdrawalPaused));
    let job = queue.jobs.iter().find(|job| job.id() == fence.source())?;
    let operation = queue
        .withdrawals
        .ledgers
        .get(&job.id())?
        .held_operation(fence)?;
    if !operation.claim().matches_job(job) {
        return None;
    }
    let row = operation.claim().row();
    let recoverable = queue.withdrawals.recoverable.contains(&fence);
    let message = match operation.outcome()? {
        WithdrawalOutcome::Failed(WithdrawalFailure::AppToken) => Message::QueueResumeToken,
        WithdrawalOutcome::Failed(WithdrawalFailure::ApiChanged) => Message::QueueResumeApi,
        WithdrawalOutcome::Failed(WithdrawalFailure::UpdateRequired(_)) => {
            Message::QueueResumeUpdate
        }
        WithdrawalOutcome::Failed(WithdrawalFailure::CheckAccount) => {
            let status = match operation.account_check() {
                Some(WithdrawalAccountCheck::Verified(_)) => Message::QueueResumeVerified,
                Some(WithdrawalAccountCheck::Rejected(_)) if recoverable => {
                    Message::QueueResumeVerified
                }
                Some(WithdrawalAccountCheck::Rejected(_)) => Message::QueueResumeRejected,
                Some(WithdrawalAccountCheck::Unavailable(_)) => Message::QueueResumeCheckLater,
                None => Message::QueueResumeChecking,
            };
            let response = ui.label(catalogue.queue_row(status, job.id(), row));
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_live(egui::accesskit::Live::Polite)
            });
            Message::QueueResumeAccount
        }
        WithdrawalOutcome::Succeeded(_) | WithdrawalOutcome::Failed(_) => return None,
    };
    let session = queue.command_session(job);
    let enabled = recoverable && session.is_some();
    let label = catalogue.queue_row(message, job.id(), row);
    let identity = ui.make_persistent_id((
        "resume-withdrawal",
        job.id().0,
        operation.claim().operation().get(),
    ));
    self::button(ui, identity, enabled, symbols::CHECK, &label).then_some(
        QueueCommand::AcknowledgeWithdrawal {
            fence,
            expected_revision: job.revision(),
            session: session?,
        },
    )
}

pub(super) fn show(
    ui: &mut egui::Ui,
    queue: &SubmissionQueue,
    lifecycle: &SubmissionLifecycle,
    observation: &UexLifecycleObservation,
    catalogue: &Catalogue,
) -> Option<QueueCommand> {
    let job = lifecycle.source();
    let header = job.request().header();
    let row = observation.receipt().row();
    let ledger = queue.withdrawals.ledgers.get(&job.id());
    if header.mode != SubmissionMode::Production
        || !observation.allows_withdrawal(queue.assessed_at?)
        || ledger
            .is_some_and(|history| history.pending(row).is_none() && !history.allows_attempt(row))
    {
        return None;
    }
    let session = queue.command_session(job);
    let enabled = ledger.is_none_or(|history| history.allows_attempt(row))
        && session.is_some()
        && !queue.job_summary.sending
        && !queue.lifecycle_busy
        && queue.service_fences.is_empty()
        && queue.authenticated_quotas.is_empty();
    let message = if ledger.is_some_and(|history| history.outcome(row).is_some()) {
        Message::QueueWithdrawalRetry
    } else {
        Message::QueueWithdrawRow
    };
    let label = catalogue.queue_row(message, job.id(), row);
    let identity = ui.make_persistent_id(("withdraw", job.id().0, row.0));
    self::button(ui, identity, enabled, symbols::ARROW_BACK_UP, &label).then_some(
        QueueCommand::Withdraw {
            id: job.id(),
            expected_revision: job.revision(),
            selection: WithdrawalSelection {
                row,
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: ledger.map(SubmissionWithdrawal::revision),
            },
            session: session?,
        },
    )
}
