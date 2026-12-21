// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ticketed persistence of explicit decisions for the displayed OCR revision.

use super::{Inspection, OcrBrowser, Rows};
use crate::api::ShellState;
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::ocr_fields::{Target, Working as Field};
use std::sync::Arc;
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, OcrDraftError, OcrVersionApproval};

/// A single request for the exact revision on screen.
pub struct OcrDecisionRequest {
    /// Correlation with the pending action.
    pub ticket: InspectionTicket,
    /// Snapshot displayed before the decision.
    pub shown: Arc<OcrDraft>,
    decision: Choice,
}

enum Choice {
    Local(OcrDecision<'static>),
    Version(OcrVersionApproval),
    Approval(Box<crate::ocr_comparison::Approval>),
    Status(Box<crate::ocr_comparison::Selection>),
}

impl OcrDecisionRequest {
    /// Returns the decision for the local transaction.
    #[must_use]
    pub fn decision(&self) -> OcrDecision<'_> {
        match &self.decision {
            Choice::Local(decision) => *decision,
            Choice::Version(selected) => OcrDecision::ConfirmVersion(selected),
            Choice::Approval(action) => action.decision(),
            Choice::Status(action) => action.decision(),
        }
    }
}

pub(crate) struct AgeEditor {
    ticket: InspectionTicket,
    pub(crate) checked: Timestamp,
    pub(crate) editing: bool,
    pub(crate) input: String,
    pub(crate) error: bool,
    pub(crate) warned: Option<Timestamp>,
    pub(crate) version: Option<OcrVersionApproval>,
    pub(crate) version_focus: Option<egui::Id>,
    pub(crate) action_focus: Option<egui::Id>,
    waiting: Option<(InspectionTicket, Kind)>,
    failed: Option<Kind>,
    pub(crate) request: Option<OcrDecision<'static>>,
}

#[derive(Clone, Copy)]
enum Kind {
    Time,
    Version,
    Approval(Target),
    Selection(CommodityId),
}

impl AgeEditor {
    pub(crate) fn expired(&self, draft: &OcrDraft) -> bool {
        use tallyline_shared_kernel::api::model::{AgeValidity, ObservationAgeSettings};
        draft.observation_age(ObservationAgeSettings::baseline(), self.checked)
            == AgeValidity::TooOld
    }

    pub(crate) fn pending(&self) -> bool {
        self.waiting.is_some() || self.request.is_some() || self.version.is_some()
    }

    pub(crate) fn failure(&self, catalogue: &crate::api::Catalogue) -> Option<String> {
        Some(match self.failed? {
            Kind::Version => catalogue.label(Message::HomeOcrVersionFailed).to_owned(),
            Kind::Time => catalogue.label(Message::HomeOcrTimeFailed).to_owned(),
            Kind::Approval(target) => target.approval_failure(catalogue),
            Kind::Selection(id) => catalogue.manual_commodity(Message::HomeOcrSourceFailed, id),
        })
    }

    pub(crate) fn saving_version(&self) -> bool {
        self.version.is_some() || matches!(self.waiting, Some((_, Kind::Version)))
    }

    pub(crate) fn saving_approval(&self) -> Option<Message> {
        let (_, Kind::Approval(target)) = self.waiting? else {
            return None;
        };
        Some(match target.1 {
            Field::Price => Message::ReviewSavingPrice,
            Field::Stock => Message::ReviewSavingStock,
            Field::Status => Message::ReviewSavingStatus,
        })
    }

    pub(super) fn new(ticket: InspectionTicket, checked: Timestamp) -> Self {
        Self {
            ticket,
            checked,
            editing: false,
            input: String::new(),
            error: false,
            warned: None,
            waiting: None,
            version: None,
            version_focus: None,
            action_focus: None,
            failed: None,
            request: None,
        }
    }
}

impl ShellState {
    /// Takes the explicit decision once and locks the editor until the worker replies.
    pub fn take_ocr_decision(&mut self) -> Option<Box<OcrDecisionRequest>> {
        self.sync_ocr_comparison();
        let Inspection::Open(draft, rows, _, _) = &mut self.ocr.inspection else {
            return None;
        };
        let editor = &mut rows.age;
        if editor.waiting.is_some() {
            return None;
        }
        let decision = if let Some(selected) = editor.version.take() {
            Choice::Version(selected)
        } else if let Some(decision) = editor.request.take() {
            Choice::Local(decision)
        } else if let Some(selection) = rows.review.take_status() {
            Choice::Status(selection)
        } else {
            Choice::Approval(rows.review.take_approval()?)
        };
        let kind = match &decision {
            Choice::Version(_) => Kind::Version,
            Choice::Status(action) => Kind::Selection(action.id),
            Choice::Approval(action) => Kind::Approval(action.target()),
            Choice::Local(
                OcrDecision::ChoosePrice(id, _)
                | OcrDecision::ChooseStock(id, _)
                | OcrDecision::ClearStatus(id)
                | OcrDecision::ChooseSizes(id, _)
                | OcrDecision::CorrectPrice(id, _)
                | OcrDecision::CorrectStock(id, _),
            ) => Kind::Selection(*id),
            Choice::Local(_) => Kind::Time,
        };
        let Some(ticket) = self.ocr.sequence.next() else {
            editor.failed = Some(kind);
            return None;
        };
        editor.failed = None;
        editor.waiting = Some((ticket, kind));
        Some(Box::new(OcrDecisionRequest {
            ticket,
            shown: Arc::clone(draft),
            decision,
        }))
    }
}

impl OcrBrowser {
    fn editing(&mut self, ticket: InspectionTicket) -> Option<(&mut Arc<OcrDraft>, &mut Rows)> {
        let Inspection::Open(draft, rows, _, _) = &mut self.inspection else {
            return None;
        };
        (rows
            .age
            .waiting
            .map_or(rows.age.ticket, |(pending, _)| pending)
            == ticket)
            .then_some((draft, rows))
    }

    pub(crate) fn checked(&mut self, ticket: InspectionTicket, checked: Timestamp) {
        if let Some((_, rows)) = self.editing(ticket) {
            rows.age.checked = checked;
        }
    }

    pub(crate) fn saved(
        &mut self,
        ticket: InspectionTicket,
        checked: Option<Timestamp>,
        result: Result<Box<OcrDraft>, OcrDraftError>,
    ) {
        let Some((draft, rows)) = self.editing(ticket) else {
            return;
        };
        let editor = &mut rows.age;
        let Some((_, kind)) = editor.waiting.take() else {
            return;
        };
        if let Some(now) = checked {
            editor.ticket = ticket;
            editor.checked = now;
        }
        match result {
            Ok(saved)
                if saved.id == draft.id
                    && Some(saved.review.revision) == draft.review.revision.checked_add(1)
                    && saved.key == draft.key
                    && saved.observed_at == draft.observed_at =>
            {
                if matches!(kind, Kind::Version) {
                    editor.action_focus = editor.version_focus.take();
                }
                let id = draft.id;
                if saved.choices != draft.choices {
                    rows.review = Default::default();
                }
                rows.correction.finish();
                *draft = Arc::from(saved);
                editor.input.clear();
                editor.editing = false;
                editor.warned = None;
                editor.error = false;
                self.created(id);
            }
            Ok(_) | Err(_) => match kind {
                Kind::Time | Kind::Version | Kind::Selection(_) => editor.failed = Some(kind),
                Kind::Approval(target) => rows.review.approval_failed(target),
            },
        }
    }
}
