// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One explicit queue decision at a time, correlated with its original image.

use super::CapturePanel;
use crate::api::model::{CaptureChoiceError, LocalCommand};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::status_line;
use egui::Ui;
use egui::accesskit::Live;
use std::collections::HashMap;
use tallyline_egui::{Theme, symbols};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};
use tallyline_workflows::api::CaptureQueue;
use tallyline_workflows::api::model::{CaptureChoice, CaptureTimeCheck};

struct Request {
    choice: CaptureChoice,
    number: usize,
    dispatched: bool,
    check: CaptureTimeCheck,
}

#[derive(Clone, Copy)]
pub(super) enum Subject {
    Channel,
    Time,
}

impl Subject {
    fn message(self, channel: Message, time: Message) -> Message {
        match self {
            Self::Channel => channel,
            Self::Time => time,
        }
    }
}

impl Request {
    fn subject(&self) -> Subject {
        if self.choice.chosen().origin().time == self.choice.expected().origin().time {
            Subject::Channel
        } else {
            Subject::Time
        }
    }
}

enum Failure {
    Future,
    Expired(Timestamp),
    Undelivered,
    Unconfirmed(Subject),
    Rejected,
    Changed,
}

#[derive(Default)]
pub(super) struct Choices {
    ticket: u64,
    active: Option<Request>,
    failures: HashMap<CaptureId, Failure>,
    last_unconfirmed: Option<CaptureId>,
}

impl ShellState {
    /// Hands one user choice to the local worker, leaving the image pending.
    pub fn take_capture_assignment(&mut self) -> Option<LocalCommand> {
        let choices = &mut self.captures.choices;
        let request = choices.active.as_mut()?;
        if request.dispatched {
            return None;
        }
        request.dispatched = true;
        let ticket = choices.ticket;
        let expected = request.choice.expected();
        let chosen = request.choice.chosen();
        Some(match request.subject() {
            Subject::Channel => LocalCommand::AssignCapture {
                ticket,
                expected,
                chosen,
            },
            Subject::Time => LocalCommand::ConfirmCaptureTime {
                ticket,
                expected,
                at: chosen.origin().time.timestamp(),
                check: request.check,
            },
        })
    }

    /// Allows another explicit choice only when the worker never received this request.
    pub fn capture_assignment_undelivered(&mut self, ticket: u64) {
        let choices = &mut self.captures.choices;
        if let Some(request) = choices.finish(ticket) {
            choices
                .failures
                .insert(request.choice.expected().origin().id, Failure::Undelivered);
        }
    }
}

impl CapturePanel {
    pub(crate) fn settings_stopped(&mut self) {
        if let Some(request) = self.choices.active.take()
            && request.dispatched
        {
            self.choices.mark_unconfirmed(&request);
        }
        self.choices
            .failures
            .retain(|_, failure| !matches!(failure, Failure::Undelivered));
    }

    pub(crate) fn assignment_finished(
        &mut self,
        ticket: u64,
        outcome: Result<(), CaptureChoiceError>,
    ) {
        let Some(request) = self.choices.finish(ticket) else {
            return;
        };
        let id = request.choice.expected().origin().id;
        match outcome {
            Err(CaptureChoiceError::Unconfirmed) => self.choices.mark_unconfirmed(&request),
            Err(CaptureChoiceError::Changed) => {
                self.choices.failures.insert(id, Failure::Rejected);
            }
            Err(CaptureChoiceError::Expired) => {
                let at = request.choice.chosen().origin().time.timestamp();
                self.choices.failures.insert(id, Failure::Expired(at));
            }
            Err(CaptureChoiceError::Future) => {
                self.choices.failures.insert(id, Failure::Future);
            }
            Ok(()) => {
                if self.queue.confirm_assignment(request.choice).is_err() {
                    self.choices.failures.insert(id, Failure::Changed);
                }
            }
        }
    }
}

impl Choices {
    pub(super) fn reconcile(&mut self, queue: &CaptureQueue) {
        if let Some(request) = &mut self.active {
            if let Some(index) = queue.position(request.choice.expected().origin().id) {
                request.number = index + 1;
            } else {
                self.active = None;
            }
        }
        self.failures.retain(|&id, _| queue.position(id).is_some());
        self.last_unconfirmed = self
            .last_unconfirmed
            .filter(|id| self.failures.contains_key(id));
    }

    fn mark_unconfirmed(&mut self, request: &Request) {
        let id = request.choice.expected().origin().id;
        self.last_unconfirmed = Some(id);
        self.failures
            .insert(id, Failure::Unconfirmed(request.subject()));
    }

    pub(super) fn expired(&self, id: CaptureId) -> Option<Timestamp> {
        match self.failures.get(&id) {
            Some(Failure::Expired(at)) => Some(*at),
            _ => None,
        }
    }

    pub(super) fn review_time(&mut self, id: CaptureId) {
        if self.expired(id).is_some() {
            self.failures.remove(&id);
        }
    }

    pub(super) fn begin(&mut self, choice: CaptureChoice, number: usize) {
        let Some(ticket) = self.ticket.checked_add(1) else {
            return;
        };
        if self.active.is_some() {
            return;
        }
        let check = match self.failures.remove(&choice.expected().origin().id) {
            Some(Failure::Expired(at)) => CaptureTimeCheck::AcceptExpired(at),
            _ => CaptureTimeCheck::Current,
        };
        self.ticket = ticket;
        self.active = Some(Request {
            choice,
            number,
            dispatched: false,
            check,
        });
    }

    fn finish(&mut self, ticket: u64) -> Option<Request> {
        if ticket != self.ticket {
            return None;
        }
        self.active.take_if(|request| request.dispatched)
    }

    pub(super) fn show_latest_warning(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        queue: &CaptureQueue,
    ) {
        if let Some(id) = self.last_unconfirmed
            && let Some(Failure::Unconfirmed(subject)) = self.failures.get(&id)
            && let Some(index) = queue.position(id)
        {
            unconfirmed(ui, catalogue, theme, index + 1, *subject);
        }
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        id: CaptureId,
        number: usize,
        subject: Subject,
    ) -> bool {
        let warning = |message| (message, symbols::ALERT_CIRCLE, "critical-fg", false);
        let (text, icon, tone, retry) = match (self.failures.get(&id), &self.active) {
            (Some(Failure::Unconfirmed(original)), _) => {
                if self.last_unconfirmed != Some(id) {
                    unconfirmed(ui, catalogue, theme, number, *original);
                }
                return false;
            }
            (Some(Failure::Rejected), _) => warning(
                catalogue
                    .label(Message::QueueCaptureRejectedChoice)
                    .to_owned(),
            ),
            (Some(Failure::Changed), _) => {
                warning(catalogue.label(Message::QueueCaptureChanged).to_owned())
            }
            (_, Some(request)) => (
                catalogue.numbered(
                    request
                        .subject()
                        .message(Message::QueueCaptureChoiceSaving, Message::QueueTimeSaving),
                    request.number,
                ),
                symbols::CLOCK_DOWN,
                "info-fg",
                false,
            ),
            (_, None) if self.ticket == u64::MAX => warning(
                catalogue
                    .label(subject.message(
                        Message::QueueCaptureChoiceExhausted,
                        Message::QueueTimeExhausted,
                    ))
                    .to_owned(),
            ),
            (Some(Failure::Future), None) => (
                catalogue
                    .label(Message::QueueObservationInFuture)
                    .to_owned(),
                symbols::CLOCK_OFF,
                "critical-fg",
                true,
            ),
            (Some(Failure::Undelivered), None) => (
                catalogue.numbered(
                    subject.message(
                        Message::QueueCaptureChoiceUndelivered,
                        Message::QueueTimeUndelivered,
                    ),
                    number,
                ),
                symbols::FILE_ALERT,
                "caution-fg",
                true,
            ),
            (None | Some(Failure::Expired(_)), None) => return true,
        };
        let response = status_line::show(ui, &text, icon, tone, theme);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
        retry
    }
}

fn unconfirmed(ui: &mut Ui, catalogue: &Catalogue, theme: Theme, number: usize, subject: Subject) {
    let text = catalogue.numbered(
        subject.message(
            Message::QueueCaptureChoiceUncertain,
            Message::QueueTimeUncertain,
        ),
        number,
    );
    let response = status_line::show(ui, &text, symbols::ALERT_CIRCLE, "critical-fg", theme);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}
