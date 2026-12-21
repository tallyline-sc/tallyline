// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit full-gate release controls; the worker owns all readiness decisions.

use crate::api::model::{QueueCommand, SubmissionControl, SubmissionFeedback, SubmissionIntent};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_reporting::api::model::{NewerObservationEvidence, ReleaseBlockReason, ReportId};
use tallyline_shared_kernel::api::model::{SubmissionMode, UexEnvironment};
use tallyline_submission::api::model::{
    AccountState, SubmissionApplicationError, SubmissionRepositoryError,
};

struct ReleaseScope {
    report: ReportId,
    version: u64,
    account: String,
    mode: SubmissionMode,
    environment: UexEnvironment,
}

impl ReleaseScope {
    fn matches_account(&self, account: &AccountState) -> bool {
        matches!(account, AccountState::Validated { username, .. } if username == &self.account)
    }
}

#[derive(Default)]
pub(crate) struct SubmissionControlState {
    pub(crate) accounts: crate::submission_accounts::SubmissionAccountChoice,
    pub(crate) pending: Option<SubmissionControl>,
    pub(crate) busy: bool,
    pub(crate) cancel: Option<(tallyline_submission::api::model::JobId, u64)>,
    pub(crate) release_build: bool,
    scope: Option<ReleaseScope>,
    pub(crate) queue: crate::api::model::SubmissionQueue,
    pub(crate) feedback: Option<crate::api::model::SubmissionFeedback>,
    pub(crate) background_feedback: Option<crate::api::model::SubmissionFeedback>,
}

impl SubmissionControlState {
    pub(crate) fn discard_revoked_copy(&mut self) {
        if let Some(SubmissionControl::Resolve {
            id,
            expected,
            action,
        }) = &self.pending
            && action.requires_source()
            && !self.queue.has_copy_source(*id, *expected)
        {
            self.queue.completed(*id, *expected);
            self.pending = None;
            self.cancel = None;
            self.busy = false;
        }
    }

    pub(crate) fn complete(&mut self, feedback: &mut Option<SubmissionFeedback>) {
        self.busy = false;
        let Some((id, expected)) = self.cancel.take() else {
            return;
        };
        let failure = match feedback {
            Some(SubmissionFeedback::Refused(reason)) => {
                Some(SubmissionApplicationError::Refused(*reason))
            }
            Some(SubmissionFeedback::Changed) => Some(SubmissionApplicationError::Repository(
                SubmissionRepositoryError::Conflict,
            )),
            Some(SubmissionFeedback::Unavailable) => Some(SubmissionApplicationError::Repository(
                SubmissionRepositoryError::Unavailable,
            )),
            Some(SubmissionFeedback::AttachmentUnavailable) => {
                if !self.queue.has_copy_source(id, expected)
                    && self.queue.jobs().iter().any(|job| {
                        job.id() == id && job.revision() == expected && job.can_offer_copy()
                    })
                {
                    *feedback = None;
                }
                None
            }
            Some(
                SubmissionFeedback::Split
                | SubmissionFeedback::Blocked(_)
                | SubmissionFeedback::Held(_)
                | SubmissionFeedback::Returned(_),
            )
            | None => None,
        };
        if let Some(failure) = failure {
            self.queue.failed(id, expected, failure);
        } else {
            self.queue.completed(id, expected);
        }
    }
}

impl ShellState {
    /// Resolves visible global mode from confirmed settings and injected build presentation.
    #[must_use]
    pub fn submission_mode(&self) -> SubmissionMode {
        let fallback = if self.submission.release_build && self.settings().onboarding_complete() {
            SubmissionMode::Production
        } else {
            SubmissionMode::DryRun
        };
        self.settings().submission_mode(fallback)
    }
    /// Reports whether an explicit queue control is waiting for its own completion.
    #[must_use]
    pub const fn submission_busy(&self) -> bool {
        self.submission.busy
    }
    /// Drains the single immutable user intent for the bounded session-owner channel.
    pub fn take_submission_command(&mut self) -> Option<SubmissionControl> {
        self.submission.pending.take()
    }
    /// Retains a passive actionable notice after failed bounded channel delivery.
    pub fn submission_delivery_failed(&mut self) {
        self.submission.busy = false;
        self.submission.pending = None;
        self.manual_mut().busy = false;
        if let Some((id, expected)) = self.submission.cancel.take() {
            self.submission.queue.failed(
                id,
                expected,
                tallyline_submission::api::model::SubmissionApplicationError::Repository(
                    tallyline_submission::api::model::SubmissionRepositoryError::Unavailable,
                ),
            );
        }
        self.submission.feedback = Some(crate::api::model::SubmissionFeedback::Unavailable);
    }
    /// Opens committed submission history only in response to a user action.
    pub fn show_submission_queue(&mut self) {
        self.show_queue_view();
    }
    pub(crate) fn queue_cancel_intent(&mut self, command: crate::api::model::QueueCommand) {
        if self.submission.busy {
            return;
        }
        let (id, expected_revision, control) = match command {
            QueueCommand::AcknowledgeWithdrawal {
                fence,
                expected_revision,
                session,
            } => (
                fence.source(),
                expected_revision,
                SubmissionControl::AcknowledgeWithdrawal {
                    fence,
                    expected: expected_revision,
                    session,
                },
            ),
            QueueCommand::Withdraw {
                id,
                expected_revision,
                selection,
                session,
            } => (
                id,
                expected_revision,
                SubmissionControl::Withdraw {
                    id,
                    expected: expected_revision,
                    selection,
                    session,
                    mode: self.submission_mode(),
                },
            ),
            QueueCommand::RefreshLifecycle {
                id,
                expected_revision,
                expected_lifecycle,
            } => (
                id,
                expected_revision,
                SubmissionControl::RefreshLifecycle {
                    id,
                    expected: expected_revision,
                    expected_lifecycle,
                },
            ),
            QueueCommand::Split {
                session,
                id,
                expected_revision,
                preview,
            } => (
                id,
                expected_revision,
                SubmissionControl::Split {
                    session,
                    id,
                    expected: expected_revision,
                    preview,
                },
            ),
            QueueCommand::Resolve {
                id,
                expected_revision,
                action,
            } => (
                id,
                expected_revision,
                SubmissionControl::Resolve {
                    id,
                    expected: expected_revision,
                    action,
                },
            ),
            crate::api::model::QueueCommand::Cancel {
                id,
                expected_revision,
            } => (
                id,
                expected_revision,
                SubmissionControl::Cancel {
                    id,
                    expected: expected_revision,
                },
            ),
            crate::api::model::QueueCommand::Retry {
                id,
                expected_revision,
            } => (
                id,
                expected_revision,
                SubmissionControl::Retry {
                    id,
                    expected: expected_revision,
                },
            ),
        };
        self.submission.pending = Some(control);
        self.submission.scope = None;
        self.submission.cancel = Some((id, expected_revision));
        self.submission.busy = true;
        self.submission.feedback = None;
    }
    fn release_intent(&mut self, intent: SubmissionIntent) {
        if !self.can_release() {
            return;
        }
        let Some(report) = self.manual().selected() else {
            return;
        };
        let AccountState::Validated { username, .. } = self.credentials().account() else {
            return;
        };
        let command = SubmissionControl::Release {
            id: report.id(),
            expected: report.version(),
            account: username.clone(),
            intent,
        };
        let mode = match intent {
            SubmissionIntent::Manual(mode) => mode,
            SubmissionIntent::OnboardingTest => SubmissionMode::DryRun,
        };
        self.submission.scope = Some(ReleaseScope {
            report: report.id(),
            version: report.version(),
            account: username.clone(),
            mode,
            environment: self
                .game_witness()
                .settings
                .environment_mapping
                .environment(report.key().environment()),
        });
        self.submission.pending = Some(command);
        self.submission.busy = true;
        self.manual_mut().busy = true;
        self.submission.feedback = None;
    }
    fn release_scope(&self) -> Option<&ReleaseScope> {
        let report = self.manual().selected()?;
        self.submission.scope.as_ref().filter(|scope| {
            scope.report == report.id()
                && scope.version == report.version()
                && scope.environment
                    == self
                        .game_witness()
                        .settings
                        .environment_mapping
                        .environment(report.key().environment())
        })
    }

    pub(crate) fn show_submission_feedback(&self, ui: &mut egui::Ui, catalogue: &Catalogue) {
        if let Some(feedback) = self.submission_feedback() {
            let scope = self.release_scope();
            if let SubmissionFeedback::Blocked(blocks) = feedback
                && scope.is_some_and(|scope| !scope.matches_account(self.credentials().account()))
            {
                ui.label(catalogue.label(Message::ReleaseChanged));
                if blocks.contains(&ReleaseBlockReason::ObservationAgeUnconfirmed) {
                    ui.label(catalogue.label(Message::QueueAgeUnconfirmed));
                }
                return;
            }
            let report = scope.and_then(|_| self.manual().selected());
            crate::submission_feedback::show(ui, feedback, report, catalogue);
        }
    }

    fn submission_feedback(&self) -> Option<&SubmissionFeedback> {
        self.submission.feedback.as_ref().filter(|feedback| {
            !matches!(feedback, SubmissionFeedback::Blocked(_))
                || self.submission.scope.is_none()
                || self.release_scope().is_some()
        })
    }

    fn attachment_block(&self) -> Option<Message> {
        if self.manual().inspector.active() {
            return Some(Message::AttachmentInspectBlock);
        }
        let selection = &self.manual().attachment;
        if selection.crop.repairing() {
            return Some(Message::AttachmentMissingOrChanged);
        }
        if selection.crop.active() {
            return Some(Message::AttachmentCropPending);
        }
        self.manual().selected()?.attachment()?;
        selection
            .selection_edited()
            .then_some(Message::AttachmentSourcePending)
    }

    fn can_release(&self) -> bool {
        !self.submission.busy
            && self.ready()
            && !self.manual().busy
            && self.manual().selected().is_some()
            && self.attachment_block().is_none()
            && !self.manual().inputs_pending()
            && matches!(self.credentials().account(), AccountState::Validated { .. })
    }
}
/// Draws fixed-source release and test actions without claiming numerical or historical readiness.
pub fn show_submission_controls(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    if state.manual().selected().is_none() && state.submission_feedback().is_none() {
        return;
    }
    ui.separator();
    ui.heading(catalogue.label(Message::ReleaseTitle));
    let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
    crate::api::show_submission_mode(ui, state.submission_mode(), catalogue, theme);
    ui.label(catalogue.label(Message::ReleaseFullGate));
    state.show_submission_feedback(ui, catalogue);
    if let Some(block) = state.attachment_block() {
        ui.label(catalogue.label(block));
    }
    let Some(report) = state.manual().selected() else {
        return;
    };
    ui.label(
        tallyline_egui::TypeStyle::BODY_STRONG
            .text(crate::manual_views::context_label(report.key(), catalogue)),
    );
    ui.label(format!(
        "{} {}",
        catalogue.label(Message::ManualObserved),
        crate::attachment_views::format_time(report.observed_at(), catalogue)
    ));
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                state.can_release(),
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReleaseManual),
                )),
            )
            .clicked()
        {
            state.release_intent(SubmissionIntent::Manual(state.submission_mode()));
        }
        if ui
            .add_enabled(
                state.can_release(),
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReleaseTest),
                )),
            )
            .clicked()
        {
            state.release_intent(SubmissionIntent::OnboardingTest);
        }
    });
    if let Some(command) = decision(ui, state, catalogue) {
        state.submission.pending = Some(command);
        state.submission.busy = true;
        state.manual_mut().busy = true;
    }
}

fn decision(
    ui: &mut egui::Ui,
    state: &ShellState,
    catalogue: &Catalogue,
) -> Option<SubmissionControl> {
    let scope = state.release_scope()?;
    let SubmissionFeedback::Blocked(blocks) = state.submission.feedback.as_ref()? else {
        return None;
    };
    if scope.matches_account(state.credentials().account())
        && let Some(choice) = newer_decision(ui, state, scope, blocks, catalogue)
    {
        return Some(choice);
    }
    if blocks.contains(&ReleaseBlockReason::ObservationAgeUnconfirmed)
        && ui
            .add_enabled(
                !state.submission.busy && !state.manual().busy && !state.manual().inputs_pending(),
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReleaseConfirmAge),
                )),
            )
            .clicked()
    {
        return Some(SubmissionControl::ConfirmAge {
            id: scope.report,
            expected: scope.version,
        });
    }
    None
}

fn newer_decision(
    ui: &mut egui::Ui,
    state: &ShellState,
    scope: &ReleaseScope,
    blocks: &[ReleaseBlockReason],
    catalogue: &Catalogue,
) -> Option<SubmissionControl> {
    let report = state.manual().selected()?;
    for block in blocks {
        let ReleaseBlockReason::NewerObservationSent {
            row: id,
            observed_at,
        } = block
        else {
            continue;
        };
        let Some(row) = report.rows().iter().find(|row| row.id() == *id) else {
            continue;
        };
        let (Some(price), Some(stock), Some(status)) = (row.price(), row.stock(), row.status())
        else {
            continue;
        };
        ui.label(format!(
            "{} {} \u{b7} {} {} \u{b7} {} {} \u{b7} {} {} \u{b7} {} {}",
            catalogue.label(Message::QueueRow),
            id.0,
            catalogue.label(Message::ReleaseCommodity),
            row.commodity().0,
            catalogue.label(Message::ReleasePrice),
            crate::number_text::price(price, catalogue),
            catalogue.label(Message::ReleaseStockValue),
            crate::number_text::quantity(stock, catalogue),
            catalogue.label(Message::ReleaseStatus),
            status
        ));
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::ReleaseNewestObservation),
            crate::attachment_views::format_time(*observed_at, catalogue)
        ));
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::ReleaseAccountValue),
            scope.account
        ));
        let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
        crate::api::show_submission_mode(ui, scope.mode, catalogue, theme);
        if ui
            .add_enabled(
                state.can_release(),
                egui::Button::new(tallyline_egui::button_text(format!(
                    "{} {} {}",
                    catalogue.label(Message::ReleaseOlderPrefix),
                    id.0,
                    catalogue.label(Message::ReleaseOlderSuffix)
                ))),
            )
            .clicked()
            && let Ok(evidence) = NewerObservationEvidence::new(
                &scope.account,
                scope.mode,
                scope.environment,
                *observed_at,
            )
        {
            return Some(SubmissionControl::ConfirmNewer {
                id: scope.report,
                expected: scope.version,
                row: *id,
                evidence,
            });
        }
    }
    None
}
