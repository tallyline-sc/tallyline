// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit full-gate release controls; the worker owns all readiness decisions.

use crate::api::model::{QueueCommand, SubmissionControl, SubmissionFeedback, SubmissionIntent};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_shared_kernel::api::model::SubmissionMode;
use tallyline_submission::api::model::{
    AccountState, SubmissionApplicationError, SubmissionRepositoryError,
};

#[derive(Default)]
pub(crate) struct SubmissionControlState {
    pub(crate) accounts: crate::submission_accounts::SubmissionAccountChoice,
    pub(crate) pending: Option<SubmissionControl>,
    pub(crate) busy: bool,
    pub(crate) cancel: Option<(tallyline_submission::api::model::JobId, u64)>,
    pub(crate) release_build: bool,
    pub(crate) scope: Option<(String, SubmissionMode)>,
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
        self.submission.scope = Some((username.clone(), mode));
        self.submission.pending = Some(command);
        self.submission.busy = true;
        self.manual_mut().busy = true;
        self.submission.feedback = None;
    }
    fn can_release(&self) -> bool {
        !self.submission.busy
            && self.ready()
            && !self.manual().busy
            && self.manual().selected().is_some()
            && !self.manual().inputs_pending()
            && matches!(self.credentials().account(), AccountState::Validated { .. })
    }
}
/// Draws fixed-source release and test actions without claiming numerical or historical readiness.
pub fn show_submission_controls(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    if state.manual().selected().is_none() && state.submission.feedback.is_none() {
        return;
    }
    ui.separator();
    ui.heading(catalogue.label(Message::ReleaseTitle));
    let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
    crate::api::show_submission_mode(ui, state.submission_mode(), catalogue, theme);
    ui.label(catalogue.label(Message::ReleaseFullGate));
    if let Some(feedback) = &state.submission.feedback {
        crate::submission_feedback::show(ui, feedback, catalogue);
    }
    let Some(report) = state.manual().selected().cloned() else {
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
    show_newer_choices(ui, state, &report, catalogue);
    let needs_age = matches!(&state.submission.feedback, Some(crate::api::model::SubmissionFeedback::Blocked(blocks)) if blocks.contains(&tallyline_reporting::api::model::ReleaseBlockReason::ObservationAgeUnconfirmed));
    if needs_age
        && ui
            .add_enabled(
                !state.submission.busy && !state.manual().busy && !state.manual().inputs_pending(),
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReleaseConfirmAge),
                )),
            )
            .clicked()
    {
        state.submission.pending = Some(SubmissionControl::ConfirmAge {
            id: report.id(),
            expected: report.version(),
        });
        state.submission.busy = true;
        state.manual_mut().busy = true;
    }
}

fn show_newer_choices(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    report: &tallyline_reporting::api::model::Report,
    catalogue: &Catalogue,
) {
    let Some((account, mode)) = state.submission.scope.clone() else {
        return;
    };
    let Some(crate::api::model::SubmissionFeedback::Blocked(blocks)) = &state.submission.feedback
    else {
        return;
    };
    let choices = blocks
        .iter()
        .filter_map(|block| {
            if let tallyline_reporting::api::model::ReleaseBlockReason::NewerObservationSent {
                row,
                observed_at,
            } = block
            {
                Some((*row, *observed_at))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    for (id, observed_at) in choices {
        let Some(row) = report.rows().iter().find(|row| row.id() == id) else {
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
            crate::attachment_views::format_time(observed_at, catalogue)
        ));
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::ReleaseAccountValue),
            account
        ));
        let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
        crate::api::show_submission_mode(ui, mode, catalogue, theme);
        let same_account = matches!(state.credentials().account(),AccountState::Validated {username,..} if username == &account);
        if ui
            .add_enabled(
                state.can_release() && same_account,
                egui::Button::new(tallyline_egui::button_text(format!(
                    "{} {} {}",
                    catalogue.label(Message::ReleaseOlderPrefix),
                    id.0,
                    catalogue.label(Message::ReleaseOlderSuffix)
                ))),
            )
            .clicked()
        {
            let environment = state
                .game_witness()
                .settings
                .environment_mapping
                .environment(report.key().environment());
            if let Ok(evidence) = tallyline_reporting::api::model::NewerObservationEvidence::new(
                &account,
                mode,
                environment,
                observed_at,
            ) {
                state.submission.pending = Some(SubmissionControl::ConfirmNewer {
                    id: report.id(),
                    expected: report.version(),
                    row: id,
                    evidence,
                });
                state.submission.busy = true;
                state.manual_mut().busy = true;
            }
        }
    }
}
