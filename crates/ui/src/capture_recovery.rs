// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit inspection for the selected, admitted queue image.

use crate::api::model::{CaptureInspection, CaptureRequest, CaptureReview, CaptureReviewFailure};
use crate::api::{Catalogue, ShellState};
use crate::attachment_controls::{self, status};
use crate::attachment_corners::CornerAction;
use crate::catalogue::Message;
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::panel_inspection::{CornerForm, InspectionFailure};
use crate::panel_reading::PanelContext;
use egui::Ui;
use std::sync::Arc;
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::{CaptureId, UexEnvironment};
use tallyline_workflows::api::model::{EstimatedPanels, LocateMiss, PanelProposal, ProfileMiss};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) id: CaptureId,
    pub(crate) channel: GameEnvironment,
    pub(crate) environment: UexEnvironment,
}

#[derive(Default)]
pub(crate) struct Recovery {
    state: Search,
    pub(crate) form: Option<Box<CornerForm>>,
    queued: Option<CaptureRequest>,
    focus_button: bool,
}

#[derive(Default)]
enum Search {
    #[default]
    Idle,
    Waiting {
        ticket: InspectionTicket,
        label: Message,
    },
    Answer(Result<PanelProposal, CaptureReviewFailure>),
}

impl ShellState {
    /// Transfers a single explicit queue inspection to the worker.
    pub fn take_capture_inspection(&mut self) -> Option<CaptureRequest> {
        self.recovery.queued.take()
    }
}

impl Recovery {
    pub(crate) fn invalidates_preview(&self) -> bool {
        matches!(
            self.state,
            Search::Waiting { .. } | Search::Answer(Err(CaptureReviewFailure::NotReady))
        )
    }

    pub(crate) fn receive(
        &mut self,
        ticket: InspectionTicket,
        result: Result<CaptureReview, CaptureReviewFailure>,
    ) {
        if matches!(self.state, Search::Waiting { ticket: current, .. } if current == ticket) {
            self.state = Search::Answer(match result {
                Ok(CaptureReview::Located(outline)) => Ok(outline),
                Ok(CaptureReview::Corrected(_)) => Err(CaptureReviewFailure::Unavailable),
                Err(reason) => Err(reason),
            });
        } else if let Some(form) = &mut self.form
            && form.pending == Some(ticket)
        {
            form.pending = None;
            let response = match result {
                Ok(CaptureReview::Corrected(pair)) => Ok(Arc::from(pair)),
                Err(CaptureReviewFailure::Selection(reason)) => {
                    Err(InspectionFailure::Selection(reason))
                }
                Err(CaptureReviewFailure::NotReady) => {
                    self.form = None;
                    self.state = Search::Answer(Err(CaptureReviewFailure::NotReady));
                    return;
                }
                Err(CaptureReviewFailure::Changed) => Err(InspectionFailure::OriginalChanged),
                Err(CaptureReviewFailure::Source) => Err(InspectionFailure::OriginalMissing),
                Ok(CaptureReview::Located(_))
                | Err(CaptureReviewFailure::Reader | CaptureReviewFailure::Unavailable) => {
                    Err(InspectionFailure::Unavailable)
                }
            };
            form.result = Some(response);
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        target: Target,
        context: PanelContext,
        sequence: &mut InspectionSequence,
    ) {
        if let Some(form) = &mut self.form {
            ui.label(catalogue.label(Message::QueueCapturePrivacy));
            ui.label(catalogue.label(Message::AttachmentPanelHelp));
            let available = !form.readings.pending() && !context.checking_group();
            match form.controls(ui, catalogue, context, sequence, available) {
                CornerAction::Close => {
                    self.form = None;
                    self.queued = None;
                    self.focus_button = true;
                }
                CornerAction::Preview(ticket, selection) => {
                    self.queued = Some(CaptureRequest {
                        ticket,
                        id: target.id,
                        operation: CaptureInspection::Correct(selection),
                    });
                }
                CornerAction::None => {
                    if form.pending.is_none() {
                        self.queued = None;
                    }
                }
            }
            return;
        }
        let (key, busy) = match self.state {
            Search::Idle => (Message::QueueCaptureLocate, false),
            Search::Waiting { label, .. } => (label, true),
            Search::Answer(answer @ Err(CaptureReviewFailure::NotReady)) => {
                blocked(ui, catalogue, outcome(answer));
                return;
            }
            Search::Answer(_) => (Message::QueueCaptureReimport, false),
        };
        if ui
            .push_id(Message::QueueCaptureLocate, |ui| {
                crate::pending_action::clicked(ui, catalogue.label(key), busy, &[])
            })
            .inner
        {
            let Some(ticket) = sequence.next() else {
                self.state = Search::Answer(Err(CaptureReviewFailure::Unavailable));
                return;
            };
            self.queued = Some(CaptureRequest {
                ticket,
                id: target.id,
                operation: CaptureInspection::Locate,
            });
            self.state = Search::Waiting { ticket, label: key };
        }
        match self.state {
            Search::Idle => (),
            Search::Waiting { .. } => {
                status(ui, catalogue, Message::QueueCaptureLocating);
            }
            Search::Answer(answer) => {
                status(ui, catalogue, outcome(answer));
                if matches!(answer, Ok(_) | Err(CaptureReviewFailure::Reader)) {
                    self.offer_correction(ui, catalogue, answer.ok());
                }
            }
        }
    }

    fn offer_correction(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        proposal: Option<PanelProposal>,
    ) {
        let coords = match proposal {
            Some(
                PanelProposal::Measured { shop, location }
                | PanelProposal::Estimated { shop, location, .. },
            ) => Some([shop, location]),
            Some(PanelProposal::Missing(_)) | None => None,
        };
        let key = if coords.is_some() {
            Message::QueueCaptureReviewCorners
        } else {
            Message::QueueCaptureCrop
        };
        let open = attachment_controls::button(ui, catalogue, key, key, true);
        if std::mem::take(&mut self.focus_button) {
            open.request_focus();
        }
        if open.clicked() {
            crate::outline_fields::clear(ui);
            let mut form = CornerForm {
                focus_header: true,
                ..Default::default()
            };
            if let Some(pair) = coords {
                [form.shop, form.location] =
                    pair.map(|outline| outline.map(|point| point.map(|edge| edge.to_string())));
            }
            self.form = Some(Box::new(form));
        }
    }
}

pub(crate) fn blocked(ui: &mut Ui, catalogue: &Catalogue, reason: Message) {
    let key = Message::QueueCaptureReimport;
    let action = attachment_controls::button(ui, catalogue, key, key, false);
    let explanation = status(ui, catalogue, reason);
    ui.ctx().accesskit_node_builder(action.id, |node| {
        node.push_described_by(explanation.accesskit_id());
    });
}

fn outcome(answer: Result<PanelProposal, CaptureReviewFailure>) -> Message {
    match answer {
        Ok(PanelProposal::Missing(ProfileMiss::Unmatched(reason))) => match reason {
            LocateMiss::NotLocated => Message::QueueCaptureIncomplete,
            LocateMiss::WrongScreen => Message::QueueCaptureWrongScreen,
            LocateMiss::LayoutLabelsNotRecognised => Message::QueueCaptureLayout,
        },
        Ok(PanelProposal::Missing(ProfileMiss::Ambiguous)) => Message::QueueCaptureAmbiguous,
        Ok(PanelProposal::Measured { .. }) => Message::QueueCaptureMeasured,
        Ok(PanelProposal::Estimated { estimated, .. }) => match estimated {
            EstimatedPanels::Shop => Message::QueueCaptureEstimateShop,
            EstimatedPanels::Location => Message::QueueCaptureEstimateField,
            EstimatedPanels::Both => Message::QueueCaptureEstimateBoth,
        },
        Err(CaptureReviewFailure::NotReady) => Message::QueueCaptureNotReady,
        Err(CaptureReviewFailure::Changed) => Message::QueueCaptureOriginalChanged,
        Err(CaptureReviewFailure::Source) => Message::QueueCaptureOriginalMissing,
        Err(CaptureReviewFailure::Reader) => Message::QueueCaptureReader,
        Err(CaptureReviewFailure::Unavailable | CaptureReviewFailure::Selection(_)) => {
            Message::QueueCaptureUnavailable
        }
    }
}
