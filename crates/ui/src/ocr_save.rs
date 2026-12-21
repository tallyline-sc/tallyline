// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local handover of the displayed worksheet, independent of submission.

#[path = "ocr_save_view.rs"]
mod view;

use crate::api::{Catalogue, ShellState};
use crate::attachment_controls;
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::ocr_combine::Combine;
use crate::ocr_navigation::Cursor;
use egui::Ui;
use std::sync::Arc;
use tallyline_shared_kernel::api::model::{CaptureId, ReportId};
use tallyline_workflows::api::model::{
    DraftEvidence, IncomingPages, OcrDraftError, OcrMergePlan, PanelCopyFailure, PanelSpace,
};

/// One request to the serial worker, bound to its preceding decision.
#[derive(Clone, Debug)]
pub enum OcrSaveAction {
    /// Save a new draft when no matching reports exist.
    Create,
    /// Keep all reports in the displayed grouping unchanged.
    Separate(InspectionTicket),
    /// Inspect the queued worksheet against one report without transferring pages.
    Compare {
        /// Worker ticket for the set of nearby reports.
        ticket: InspectionTicket,
        /// Chosen report from that set.
        target: ReportId,
    },
    /// Transfer the reviewed images and working values.
    Join {
        /// Worker ticket for the comparison.
        ticket: InspectionTicket,
        /// Explicit source of each differing field.
        plan: Arc<OcrMergePlan<IncomingPages>>,
    },
}

/// A user-requested snapshot for storage on the local worker.
pub struct OcrSaveRequest {
    ticket: InspectionTicket,
    action: OcrSaveAction,
    draft: DraftEvidence,
}

impl OcrSaveRequest {
    /// Identifies this attempt, including a retry of an unchanged worksheet.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.ticket
    }

    /// Identifies the worker's grouping decision for explicit separation.
    #[must_use]
    pub const fn separate_from(&self) -> Option<InspectionTicket> {
        match self.action {
            OcrSaveAction::Separate(ticket) => Some(ticket),
            OcrSaveAction::Create | OcrSaveAction::Compare { .. } | OcrSaveAction::Join { .. } => {
                None
            }
        }
    }

    /// Returns the selected operation without consuming the checked worksheet.
    #[must_use]
    pub const fn action(&self) -> &OcrSaveAction {
        &self.action
    }

    /// Returns the checked readings and masked sources selected by the user.
    #[must_use]
    pub const fn draft(&self) -> &DraftEvidence {
        &self.draft
    }
}

/// A local commit or a grouping decision that still requires a user action.
#[derive(Debug)]
pub enum OcrSaveOutcome {
    /// The new Draft owns all submitted queue entries.
    Created(ReportId),
    /// Matching reports in the same terminal, channel and time window.
    Choose(Vec<ReportId>),
    /// A comparison that requires explicit field choices and confirmation.
    Review(OcrMergePlan<IncomingPages>),
    /// The chosen existing draft owns the incoming pages.
    Joined(ReportId),
}

pub(crate) struct SaveAction {
    action: OcrSaveAction,
    trigger: egui::Id,
}

#[derive(Default)]
pub(crate) enum SaveState {
    #[default]
    Idle,
    Queued {
        trigger: egui::Id,
        preview: InspectionTicket,
        request: Box<OcrSaveRequest>,
    },
    Waiting {
        trigger: egui::Id,
        preview: InspectionTicket,
        ticket: InspectionTicket,
        captures: Vec<CaptureId>,
        action: OcrSaveAction,
    },
    Choice {
        preview: InspectionTicket,
        ticket: InspectionTicket,
        reports: Vec<ReportId>,
    },
    Review {
        origin: Option<egui::Id>,
        preview: InspectionTicket,
        ticket: InspectionTicket,
        combine: Combine<IncomingPages>,
        cursor: Cursor,
    },
    Joined(ReportId),
    Notice(Message),
}

impl SaveState {
    pub(crate) fn stopped(&mut self) {
        if matches!(
            self,
            Self::Queued { .. } | Self::Waiting { .. } | Self::Choice { .. } | Self::Review { .. }
        ) {
            *self = Self::Notice(Message::QueueSaveUnavailable);
        }
    }

    pub(crate) fn pending(&self) -> bool {
        matches!(self, Self::Queued { .. } | Self::Waiting { .. })
    }

    pub(crate) fn locked(&self, current: InspectionTicket) -> bool {
        match self {
            Self::Waiting { .. } | Self::Queued { .. } => true,
            Self::Choice { preview, .. } | Self::Review { preview, .. } => current == *preview,
            Self::Idle | Self::Notice(_) | Self::Joined(_) => false,
        }
    }

    pub(crate) fn status(&self, ui: &mut Ui, catalogue: &Catalogue) {
        let message = match self {
            Self::Notice(message) => *message,
            Self::Joined(id) => {
                crate::diagnostics::status(
                    ui,
                    &catalogue.report_number(Message::QueueJoinDone, *id),
                );
                return;
            }
            Self::Waiting {
                action: OcrSaveAction::Compare { .. },
                ..
            } => Message::QueueJoinWaiting,
            Self::Queued { .. } | Self::Waiting { .. } => Message::QueueSaveWaiting,
            Self::Idle | Self::Choice { .. } | Self::Review { .. } => return,
        };
        attachment_controls::status(ui, catalogue, message);
    }

    pub(crate) fn queue(
        &mut self,
        preview: InspectionTicket,
        ticket: Option<InspectionTicket>,
        action: SaveAction,
        draft: Option<DraftEvidence>,
    ) {
        let SaveAction { action, trigger } = action;
        *self = match (ticket, draft) {
            (Some(ticket), Some(draft)) => Self::Queued {
                trigger,
                preview,
                request: Box::new(OcrSaveRequest {
                    ticket,
                    action,
                    draft,
                }),
            },
            _ => Self::Notice(Message::QueueSaveInvalid),
        };
    }

    pub(crate) fn take(
        &mut self,
        current: Option<InspectionTicket>,
    ) -> Option<Box<OcrSaveRequest>> {
        if !matches!(self, Self::Queued { .. }) {
            return None;
        }
        let Self::Queued {
            trigger,
            preview,
            request,
        } = std::mem::take(self)
        else {
            return None;
        };
        if current != Some(preview) {
            *self = Self::Notice(Message::QueueSaveChanged);
            return None;
        }
        *self = Self::Waiting {
            trigger,
            preview,
            ticket: request.ticket,
            action: request.action.clone(),
            captures: request
                .draft
                .pages()
                .iter()
                .map(|page| page.source().capture())
                .collect(),
        };
        Some(request)
    }
}

impl ShellState {
    pub(crate) fn receive_ocr_save(
        &mut self,
        ticket: InspectionTicket,
        result: Result<OcrSaveOutcome, OcrDraftError>,
    ) {
        let SaveState::Waiting {
            trigger,
            preview,
            ticket: expected,
            action,
            captures,
        } = &mut self.ocr_save
        else {
            return;
        };
        if ticket != *expected {
            return;
        }
        self.ocr_save = match (action, result) {
            (
                OcrSaveAction::Create | OcrSaveAction::Separate(_),
                Ok(OcrSaveOutcome::Created(id)),
            ) => {
                let captures = std::mem::take(captures);
                let trigger = *trigger;
                self.remove_committed_captures(&captures, trigger);
                self.ocr.created(id);
                SaveState::Notice(Message::QueueSaveDone)
            }
            (OcrSaveAction::Join { plan, .. }, Ok(OcrSaveOutcome::Joined(id)))
                if plan.pair().current() == id =>
            {
                let captures = std::mem::take(captures);
                let trigger = *trigger;
                self.remove_committed_captures(&captures, trigger);
                self.ocr.joined(id);
                SaveState::Joined(id)
            }
            (OcrSaveAction::Compare { target, .. }, Ok(OcrSaveOutcome::Review(plan)))
                if *target == plan.pair().current() =>
            {
                SaveState::Review {
                    origin: Some(*trigger),
                    preview: *preview,
                    ticket,
                    combine: Combine::from_plan(plan),
                    cursor: Cursor::default(),
                }
            }
            (_, Ok(OcrSaveOutcome::Choose(reports))) if !reports.is_empty() => SaveState::Choice {
                preview: *preview,
                ticket,
                reports,
            },
            (_, Ok(_)) => SaveState::Notice(Message::QueueSaveChanged),
            (
                OcrSaveAction::Compare { .. } | OcrSaveAction::Join { .. },
                Err(OcrDraftError::Invalid),
            ) => SaveState::Notice(Message::QueueJoinInvalid),
            (_, Err(error)) => {
                let current = *preview;
                self.save_error(current, error)
            }
        };
    }

    fn save_error(&mut self, preview: InspectionTicket, error: OcrDraftError) -> SaveState {
        match error {
            OcrDraftError::Evidence(PanelCopyFailure::LowSpace { write_bytes }) => {
                self.panel_space
                    .blocked(preview, write_bytes, PanelSpace::Low);
                SaveState::Idle
            }
            OcrDraftError::Evidence(PanelCopyFailure::SpaceUnknown { write_bytes }) => {
                self.panel_space
                    .blocked(preview, write_bytes, PanelSpace::Unknown);
                SaveState::Idle
            }
            OcrDraftError::Conflict | OcrDraftError::Grouping => {
                SaveState::Notice(Message::QueueSaveChanged)
            }
            OcrDraftError::Invalid
            | OcrDraftError::Evidence(
                PanelCopyFailure::UnverifiedScale | PanelCopyFailure::MissingOrChanged,
            ) => SaveState::Notice(Message::QueueSaveInvalid),
            OcrDraftError::Unavailable | OcrDraftError::Evidence(PanelCopyFailure::Unavailable) => {
                SaveState::Notice(Message::QueueSaveUnavailable)
            }
        }
    }
}
