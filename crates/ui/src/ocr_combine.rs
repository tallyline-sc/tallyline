// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit field choices and merge confirmation for saved drafts and queue worksheets.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_difference::Source;
use crate::{attachment_controls, control_focus, diagnostics};
use egui::Ui;
use std::sync::Arc;
use tallyline_egui::TypeStyle;
use tallyline_reporting::api::model::ReportId;
use tallyline_workflows::api::model::{OcrMergePlan, OcrMergePreview, OcrSide};

pub(crate) struct Combine<I = ReportId> {
    pub(crate) plan: Arc<OcrMergePlan<I>>,
    pub(crate) phase: Phase,
    focus: Option<Message>,
}

pub(crate) enum Phase {
    Editing,
    Confirming,
    Queued,
    Waiting,
    Failed,
}

impl<I: Source> Combine<I> {
    pub(crate) fn new(pair: OcrMergePreview<I>) -> Self {
        Self::from_plan(OcrMergePlan::new(Arc::new(pair)))
    }

    pub(crate) fn from_plan(plan: OcrMergePlan<I>) -> Self {
        Self {
            plan: Arc::new(plan),
            phase: Phase::Editing,
            focus: None,
        }
    }

    pub(crate) fn editing(&self) -> bool {
        matches!(self.phase, Phase::Editing)
    }

    pub(crate) fn focus_first(&mut self, cursor: &mut crate::ocr_navigation::Cursor) {
        let pair = self.plan.pair();
        if self.plan.resolved() {
            self.focus = Some(Message::HomeOcrCombineReview);
        } else if pair
            .differences()
            .first()
            .is_some_and(|field| pair.only_side(field).is_some())
        {
            cursor.focus = Some(Message::HomeOcrMergeForward);
        } else {
            self.focus = Some(Message::HomeOcrCombineUse);
        }
    }

    pub(crate) fn choose(&mut self, ui: &mut Ui, catalogue: &Catalogue, index: usize) {
        let pair = self.plan.pair();
        let Some(field) = pair.differences().get(index) else {
            return;
        };
        let current = pair.current();
        let other = pair.other().report();
        let label = |side, saved, incoming| {
            let report = match side {
                OcrSide::Current => Some(current),
                OcrSide::Other => other,
            };
            match report {
                Some(id) => catalogue.report_number(saved, id),
                None => catalogue.label(incoming).to_owned(),
            }
        };
        if let Some(side) = pair.only_side(field) {
            diagnostics::status(
                ui,
                &label(
                    side,
                    Message::HomeOcrCombineUnique,
                    Message::QueueJoinUnique,
                ),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for side in [OcrSide::Current, OcrSide::Other] {
                let text = label(side, Message::HomeOcrCombineUse, Message::QueueJoinUse);
                let response = ui
                    .scope_builder(
                        egui::UiBuilder::new()
                            .scope_id(ui.make_persistent_id((Message::HomeOcrCombineUse, side))),
                        |ui| {
                            ui.add(
                                egui::Button::new(tallyline_egui::button_text(text))
                                    .wrap()
                                    .selected(self.plan.side(index) == Some(side)),
                            )
                        },
                    )
                    .inner;
                if self.focus == Some(Message::HomeOcrCombineUse) {
                    self.focus = None;
                    response.request_focus();
                    control_focus::reveal(ui, &response);
                }
                control_focus::retain(ui, &response);
                if response.clicked() && Arc::make_mut(&mut self.plan).select(index, side) {
                    ui.ctx().request_repaint();
                }
            }
        });
        if let Some(side) = self.plan.side(index) {
            diagnostics::status(
                ui,
                &label(
                    side,
                    Message::HomeOcrCombineSelected,
                    Message::QueueJoinSelected,
                ),
            );
        } else {
            attachment_controls::status(ui, catalogue, Message::HomeOcrCombineChoose);
        }
    }

    pub(crate) fn confirm(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        enabled: bool,
    ) -> Option<egui::Id> {
        let review = Message::HomeOcrCombineReview;
        let back = Message::HomeOcrCombineBack;
        if self.editing() {
            let button = attachment_controls::button(
                ui,
                catalogue,
                review,
                review,
                enabled && self.plan.resolved(),
            );
            if self.transition(ui, button, review, back) {
                self.phase = Phase::Confirming;
            }
            return None;
        }
        let pair = self.plan.pair();
        let current = pair.current();
        let (summary, action) = match pair.other().report() {
            Some(id) => (
                catalogue.draft_label(Message::HomeOcrCombineSummary, id, &current.0.to_string()),
                Message::HomeOcrCombineSave,
            ),
            None => (
                catalogue.report_number(Message::QueueJoinSummary, current),
                Message::QueueJoinSave,
            ),
        };
        diagnostics::status(ui, &summary);
        ui.label(
            TypeStyle::BODY.text(catalogue.at_time(Message::HomeOcrMergeEarliest, pair.earliest())),
        );
        if pair.needs_version_review() {
            attachment_controls::status(ui, catalogue, Message::HomeOcrMergeVersion);
        }
        ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeOcrCombineScope)));
        if matches!(self.phase, Phase::Failed) {
            attachment_controls::status(ui, catalogue, Message::HomeOcrCombineFailed);
        }
        if matches!(self.phase, Phase::Queued | Phase::Waiting) {
            attachment_controls::status(ui, catalogue, Message::HomeOcrCombineSaving);
        }
        let button = attachment_controls::button(ui, catalogue, back, back, true);
        if self.transition(ui, button, back, review) {
            self.phase = Phase::Editing;
            return None;
        }
        let label = catalogue.report_number(action, current);
        let save = commit_button(ui, &label, enabled, false);
        if save.clicked() && !crate::pending_action::repeated_activation(ui) {
            self.phase = Phase::Queued;
            crate::shell::wake_up(ui.ctx());
            return Some(save.id);
        }
        None
    }

    fn transition(
        &mut self,
        ui: &Ui,
        button: egui::Response,
        current: Message,
        next: Message,
    ) -> bool {
        if self.focus.take() == Some(current) {
            button.request_focus();
            control_focus::reveal(ui, &button);
        }
        if !button.clicked() || crate::pending_action::repeated_activation(ui) {
            return false;
        }
        self.focus = button.has_focus().then_some(next);
        ui.ctx().request_repaint();
        true
    }
}

pub(crate) fn commit_button(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    pending: bool,
) -> egui::Response {
    let scope = egui::UiBuilder::new().scope_id(ui.make_persistent_id(Message::HomeOcrCombineSave));
    let button = ui
        .scope_builder(scope, |ui| {
            crate::pending_action::guarded(ui, label, enabled, pending)
        })
        .inner;
    control_focus::retain(ui, &button);
    button
}
