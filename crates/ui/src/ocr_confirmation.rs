// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact-value approval on the displayed comparison and its masked source.

use super::{Check, Context, Review};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::manual_confirmation::{ValueDialog, ValueOutcome, exact_dialog};
use crate::ocr_fields::{Reading, RowReview, Target, Working};
use crate::ocr_panels::{Jump, Preview};
use crate::shop_fields::{Field, Row, Selection};
use crate::{attachment_controls, control_focus};
use egui::{Id, Ui};
use tallyline_workflows::api::model::OcrDraft;

#[path = "ocr_assessment.rs"]
mod assessment;
pub(crate) use assessment::Approval;
use assessment::Assessment;

#[derive(Default)]
pub(super) struct Confirmation {
    dialog: Option<Dialog>,
    request: Option<Box<Approval>>,
    focus: Option<Id>,
}

struct Dialog {
    kind: Working,
    trigger: Id,
    field: Id,
    opening: bool,
    selection: Option<Selection>,
}

impl Confirmation {
    pub(super) fn invalidate(&mut self) {
        self.request = None;
        if let Some(dialog) = self.dialog.take()
            && !dialog.opening
        {
            self.focus = Some(dialog.field);
        }
    }

    fn trigger(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        target: Target,
        id: Id,
        blocked: bool,
    ) -> egui::Response {
        let label = format!(
            "{} {}",
            catalogue.label(match target.1 {
                Working::Price => Message::ReviewConfirmPrice,
                Working::Stock => Message::ReviewConfirmStock,
                Working::Status => Message::ReviewConfirmStatus,
            }),
            target.0.0
        );
        let trigger = ui
            .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                ui.add_enabled(
                    !blocked,
                    egui::Button::new(tallyline_egui::button_text(&label)).wrap(),
                )
            })
            .inner;
        self.restore(ui, &trigger);
        control_focus::retain(ui, &trigger);
        trigger
    }

    fn open(
        &mut self,
        trigger: &egui::Response,
        reading: &Reading<'_>,
        preview: &Preview,
    ) -> Option<Jump> {
        if trigger.clicked() && trigger.enabled() {
            let link = reading.link.as_ref();
            let detail = match reading.kind {
                Working::Price => Some(Field::Price),
                Working::Stock => Some(Field::Quantity),
                Working::Status => None,
            };
            self.dialog = Some(Dialog {
                kind: reading.kind,
                trigger: trigger.id,
                field: reading.response.id,
                opening: true,
                selection: link
                    .zip(detail)
                    .map(|(link, detail)| Selection::new(Row::Current(link.card.index), detail)),
            });
            if let Some(link) = link
                && !preview.shows(link.key)
            {
                trigger.request_focus();
                return Some(Jump {
                    page: link.page,
                    key: link.key,
                    detail: None,
                });
            }
        }
        None
    }

    fn complete(
        &mut self,
        ui: &Ui,
        mut dialog: Dialog,
        outcome: ValueOutcome,
        shown: Assessment,
        context: &Context,
    ) {
        match outcome {
            ValueOutcome::Active => {
                dialog.opening = false;
                self.dialog = Some(dialog);
            }
            ValueOutcome::Cancel => {
                self.focus = Some(dialog.trigger);
                ui.ctx().request_repaint();
            }
            ValueOutcome::Approve => {
                self.focus = Some(dialog.field);
                self.request = Some(Box::new(Approval {
                    shown,
                    context: context.clone(),
                }));
                ui.ctx().request_repaint();
            }
        }
    }

    fn restore(&mut self, ui: &Ui, control: &egui::Response) {
        if self.focus == Some(control.id) && control.enabled() {
            self.focus = None;
            control.request_focus();
            control_focus::reveal(ui, control);
        }
    }
}

impl Review {
    pub(crate) fn take_approval(&mut self) -> Option<Box<Approval>> {
        let action = self.confirmation.request.take()?;
        self.failed_approval = None;
        Some(action)
    }

    pub(crate) fn approval_failed(&mut self, target: Target) {
        self.failed_approval = Some(target);
        if matches!(self.check, Check::Ready(..)) {
            self.check = Check::Requested;
            self.overview = Default::default();
        }
    }
}

impl RowReview<'_> {
    pub(crate) fn confirm(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        draft: &OcrDraft,
        preview: &mut Preview,
        reading: &Reading<'_>,
    ) -> Option<Jump> {
        let state = &mut self.review.confirmation;
        let expired = self.age.expired(draft);
        if expired
            && let Some(dialog) = state.dialog.take()
            && (!dialog.opening || ui.memory(|memory| memory.has_focus(dialog.trigger)))
        {
            state.focus = Some(dialog.field);
        }
        state.restore(ui, &reading.response);
        if expired {
            return None;
        }
        let Check::Ready(results, _) = &self.review.check else {
            return None;
        };
        let row = results.values.get(&self.id)?;
        let context = self.review.context.as_ref()?;
        let target = Target(self.id, reading.kind);
        if target.confirmed(draft, row) {
            attachment_controls::status(ui, catalogue, Message::ReviewConfirmed);
            return None;
        }
        let shown = target.major(row)?;
        let id = ui.make_persistent_id((reading.kind, draft.id.0, self.id.0));
        let blocked = self.age.pending() || self.age.editing || state.request.is_some();
        let trigger = state.trigger(ui, catalogue, target, id, blocked);
        if let Some(jump) = state.open(&trigger, reading, preview) {
            return Some(jump);
        }
        if state.dialog.as_ref()?.kind != reading.kind {
            return None;
        }
        let link = reading.link.as_ref();
        let mut dialog = state.dialog.take()?;
        if dialog.trigger != trigger.id || blocked {
            return None;
        }
        if dialog.opening && !trigger.clicked() {
            if ui.input(|input| input.modifiers.is_none() && input.key_pressed(egui::Key::Escape)) {
                if ui.memory(|memory| memory.focused().is_none()) {
                    trigger.request_focus();
                    control_focus::reveal(ui, &trigger);
                }
                return None;
            }
            if !trigger.has_focus() {
                return None;
            }
        }
        if let Some(link) = link
            && let Preview::Queued(request, _) | Preview::Waiting(request, _) = preview
        {
            if link.key != request.key {
                return None;
            }
            state.dialog = Some(dialog);
            return None;
        }
        let evidence = if let Some(link) = link {
            let Some(image) = preview.shop_image(ui, link.key) else {
                attachment_controls::status(ui, catalogue, Message::HomeOcrMissingSource);
                return None;
            };
            Some((image, link.card))
        } else {
            None
        };
        let (subject, value) = target.exact_value(draft, catalogue)?;
        let options = ValueDialog {
            id: id.with(draft.review.revision),
            opening: dialog.opening,
            subject,
            commodity: self.id.0,
            value: &value,
        };
        let source = crate::group_inputs::source(Some(row));
        let outcome = exact_dialog(ui.ctx(), catalogue, self.theme, options, |ui| {
            shown.comparison(ui, source, catalogue, self.theme);
            if let Some((image, card)) = evidence {
                if let Some(selection) = &mut dialog.selection {
                    selection.evidence(ui, catalogue, image, &card.row, id, &[]);
                }
            } else {
                ui.label(catalogue.label(Message::HomeOcrTyped));
            }
        });
        state.complete(ui, dialog, outcome, shown, context);
        None
    }
}
