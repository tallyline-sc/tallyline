// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chronological split with an explicit, revision-bound save.

use crate::api::model::View;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::ocr_browser::{Inspection, OcrBrowser, Read, Rows};
use crate::ocr_navigation::{Cursor, SPLIT, navigation};
use crate::{attachment_controls, diagnostics};
use egui::Ui;
use std::sync::Arc;
use tallyline_egui::TypeStyle;
use tallyline_reporting::api::model::ReportId;
use tallyline_workflows::api::model::{OcrDraft, OcrDraftError};

/// A confirmed split of the displayed revision.
pub struct OcrSplitRequest {
    /// Correlation with the open draft.
    pub ticket: InspectionTicket,
    /// Expected evidence and decisions.
    pub shown: Arc<OcrDraft>,
    /// Number of earliest captures to retain.
    pub keep: usize,
}

#[derive(Default)]
pub(crate) struct Split {
    cursor: Cursor,
    action: Action,
    order: Vec<usize>,
}

#[derive(Default)]
enum Action {
    #[default]
    Closed,
    Editing,
    Queued,
    Waiting,
    Failed,
    Stale,
}

impl Split {
    pub(crate) fn open(&self) -> bool {
        !matches!(self.action, Action::Closed)
    }

    pub(crate) fn pending(&self) -> bool {
        matches!(self.action, Action::Queued | Action::Waiting)
    }
}

impl ShellState {
    /// Takes one explicit split after other image work has finished.
    pub fn take_ocr_split(&mut self) -> Option<OcrSplitRequest> {
        if self.view() != View::Home || self.ocr.active.is_some() {
            return None;
        }
        let Inspection::Open(draft, rows, ..) = &mut self.ocr.inspection else {
            return None;
        };
        if !matches!(rows.split.action, Action::Queued) {
            return None;
        }
        let Some(ticket) = self.ocr.sequence.next() else {
            rows.split.action = Action::Failed;
            return None;
        };
        self.ocr.active = Some(Read::Split(ticket));
        rows.split.action = Action::Waiting;
        Some(OcrSplitRequest {
            ticket,
            shown: Arc::clone(draft),
            keep: rows.split.cursor.index + 1,
        })
    }
}

impl OcrBrowser {
    pub(crate) fn split_saved(
        &mut self,
        ticket: InspectionTicket,
        result: Result<ReportId, OcrDraftError>,
    ) {
        let original = self.inspection.selected();
        let Some((rows, _)) = self.complete(Read::Split(ticket)) else {
            return;
        };
        if !matches!(rows.split.action, Action::Waiting) {
            return;
        }
        match (original, result) {
            (Some(current), Ok(id)) if current != id => {
                self.inspection = Inspection::Closed;
                self.created(current);
                self.created(id);
                self.split_notice = Some(id);
            }
            (
                _,
                Err(OcrDraftError::Invalid | OcrDraftError::Grouping | OcrDraftError::Conflict),
            ) => {
                rows.split.action = Action::Stale;
            }
            _ => rows.split.action = Action::Failed,
        }
    }
}

pub(crate) fn show(ui: &mut Ui, catalogue: &Catalogue, draft: &OcrDraft, rows: &mut Rows) -> bool {
    if draft.pages.len() < 2 {
        return false;
    }
    let split = &mut rows.split;
    let expired = rows.age.expired(draft);
    if !split.open() {
        let key = Message::HomeOcrSplitOpen;
        let enabled =
            !expired && !rows.age.editing && !rows.age.pending() && !rows.correction.active();
        let open = attachment_controls::button(ui, catalogue, key, key, enabled);
        if split.cursor.focus.take() == Some(key) {
            open.request_focus();
            crate::control_focus::reveal(ui, &open);
        }
        if !open.clicked() {
            return false;
        }
        rows.merge = None;
        split.order = draft.chronological_pages();
        if open.has_focus() {
            split.cursor.focus = Some(if split.order.len() > 2 {
                Message::HomeOcrSplitMore
            } else {
                Message::HomeOcrSplitCancel
            });
        }
        split.action = Action::Editing;
        ui.ctx().request_repaint();
    }
    if expired && !split.pending() {
        split.action = Action::Stale;
    }
    let stale = matches!(split.action, Action::Stale);
    ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeOcrSplitScope)));
    ui.add_enabled_ui(!split.pending() && !stale, |ui| {
        if navigation(
            ui,
            catalogue,
            &mut split.cursor,
            draft.pages.len() - 1,
            SPLIT,
        ) {
            split.action = Action::Editing;
        }
    });
    boundary(ui, catalogue, &split.order, split.cursor.index + 1);
    ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeOcrSplitReview)));
    let status = match split.action {
        Action::Queued | Action::Waiting => Some(Message::HomeOcrSplitSaving),
        Action::Failed => Some(Message::HomeOcrSplitFailed),
        Action::Stale => Some(Message::HomeOcrSplitStale),
        Action::Closed | Action::Editing => None,
    };
    if let Some(key) = status {
        attachment_controls::status(ui, catalogue, key);
    }
    ui.horizontal_wrapped(|ui| {
        let cancel = Message::HomeOcrSplitCancel;
        let save = Message::HomeOcrSplitSave;
        let dismiss = attachment_controls::button(ui, catalogue, cancel, cancel, !split.pending());
        if split.cursor.focus == Some(cancel) {
            split.cursor.focus = None;
            dismiss.request_focus();
            crate::control_focus::reveal(ui, &dismiss);
        }
        if dismiss.clicked() {
            *split = Split::default();
            split.cursor.focus = dismiss.has_focus().then_some(Message::HomeOcrSplitOpen);
            ui.ctx().request_repaint();
        } else if attachment_controls::button(ui, catalogue, save, save, !split.pending() && !stale)
            .clicked()
        {
            split.action = Action::Queued;
            crate::shell::wake_up(ui.ctx());
        }
    });
    true
}

fn boundary(ui: &mut Ui, catalogue: &Catalogue, order: &[usize], keep: usize) {
    diagnostics::status(
        ui,
        &catalogue.page_position(Message::HomeOcrSplitCount, keep, order.len()),
    );
    for (key, index) in [
        (Message::HomeOcrSplitLast, keep - 1),
        (Message::HomeOcrSplitFirst, keep),
    ] {
        if let Some(page) = order.get(index) {
            ui.label(TypeStyle::BODY.text(catalogue.numbered(key, page + 1)));
        }
    }
}
