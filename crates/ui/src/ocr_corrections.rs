// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit, single-field corrections to a saved working row.

use super::{AgeEditor, Rows};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::group_evidence::Field;
use crate::group_overview::Target;
use crate::number_text::DecimalInput;
use crate::{control_focus, manual_frame, manual_input, pending_action};
use egui::{Id, Ui, UiBuilder};
use tallyline_egui::{NumericUnit, Theme};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrChoices, OcrDecision, OcrDraft};

#[derive(Default)]
pub(crate) struct Correction {
    editing: Option<Input>,
    restore: Option<(Field, Id)>,
}

struct Input {
    target: Target,
    number: DecimalInput,
    opening: bool,
    focus: Option<Id>,
}

impl Correction {
    pub(crate) fn active(&self) -> bool {
        self.editing.is_some()
    }

    pub(crate) fn restore_focus(&mut self, ui: &Ui, field: Field, response: &egui::Response) {
        if self.restore.is_some_and(|(previous, _)| previous == field)
            && let Some((_, focus)) = self.restore.take()
            && ui.memory(|memory| memory.focused().is_none_or(|current| current == focus))
        {
            response.request_focus();
            control_focus::reveal(ui, response);
        }
    }

    pub(crate) fn finish(&mut self) {
        self.restore = self
            .editing
            .take()
            .and_then(|input| input.focus.map(|id| (input.target.1, id)));
    }
}

impl Rows {
    pub(crate) fn corrections(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        draft: &OcrDraft,
        id: CommodityId,
        choices: &OcrChoices,
        theme: Theme,
    ) {
        let scope = ui.make_persistent_id((Message::HomeOcrEditPrice, draft.id.0, id.0));
        ui.scope_builder(UiBuilder::new().scope_id(scope), |ui| {
            let expired = self.age.expired(draft);
            if let Some(input) = &mut self.correction.editing {
                if input.edit(ui, catalogue, choices, theme, &mut self.age, expired) {
                    self.correction.finish();
                    ui.ctx().request_repaint();
                }
                return;
            }
            if expired || self.age.editing {
                return;
            }

            ui.horizontal_wrapped(|ui| {
                for field in [Field::Price, Field::Stock] {
                    self.start_correction(ui, catalogue, Target(id, field), choices);
                }
            });
        });
    }
    fn start_correction(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        Target(id, field): Target,
        choices: &OcrChoices,
    ) {
        let key = match field {
            Field::Price => Message::HomeOcrEditPrice,
            Field::Stock => Message::HomeOcrEditStock,
        };
        let label = catalogue.manual_commodity(key, id);
        let response = ui
            .push_id(key, |ui| {
                ui.add_enabled(
                    !self.age.pending(),
                    egui::Button::new(tallyline_egui::button_text(&label)).wrap(),
                )
            })
            .inner;
        self.correction.restore_focus(ui, field, &response);
        control_focus::retain(ui, &response);
        if response.clicked() && !pending_action::repeated_activation(ui) {
            let number = match field {
                Field::Price => DecimalInput::new(choices.price.map(|v| v.value)),
                Field::Stock => DecimalInput::new(choices.stock.map(|v| v.value)),
            };
            self.correction.editing = Some(Input {
                target: Target(id, field),
                number,
                opening: true,
                focus: None,
            });
            ui.ctx().request_repaint();
        }
    }
}

impl Input {
    fn decision(&self, choices: &OcrChoices) -> Result<Option<OcrDecision<'static>>, Message> {
        let Target(id, field) = self.target;
        match field {
            Field::Price => {
                let value =
                    manual_frame::price(&self.number).map_err(|()| Message::ManualInvalidPrice)?;
                Ok((value != choices.price.map(|v| v.value))
                    .then_some(OcrDecision::CorrectPrice(id, value)))
            }
            Field::Stock => {
                let value = self
                    .number
                    .parsed()
                    .map_err(|()| Message::ManualInvalidStock)?;
                Ok((value != choices.stock.map(|v| v.value))
                    .then_some(OcrDecision::CorrectStock(id, value)))
            }
        }
    }

    fn field(&mut self, ui: &mut Ui, catalogue: &Catalogue, enabled: bool) -> egui::Response {
        let Target(id, field) = self.target;
        let (key, unit, salt) = match field {
            Field::Price => (
                Message::HomeOcrNewPrice,
                NumericUnit::AuecPerScu,
                "working-price",
            ),
            Field::Stock => (Message::HomeOcrNewStock, NumericUnit::Scu, "working-stock"),
        };
        let label = catalogue.manual_commodity(key, id);
        let hint = ui.label(catalogue.label(Message::HomeOcrEditHint));
        let input = ui
            .add_enabled_ui(enabled, |ui| {
                self.number.show(ui, catalogue, salt, &label, unit)
            })
            .inner;
        ui.ctx().accesskit_node_builder(input.id, |node| {
            node.push_described_by(hint.id.accesskit_id());
        });
        if self.opening {
            self.opening = false;
            ui.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(input.id));
            input.request_focus();
            control_focus::reveal(ui, &input);
        }
        control_focus::retain(ui, &input);
        input
    }

    fn interaction(
        &mut self,
        ui: &Ui,
        input: &egui::Response,
        apply: &egui::Response,
        cancel: &egui::Response,
        ready: bool,
        expired: bool,
    ) -> bool {
        let controls = [input.id, apply.id, cancel.id];
        let enter = input.enabled()
            && ui.memory(|memory| memory.had_focus_last_frame(input.id))
            && ui
                .input(|events| events.modifiers.is_none() && events.key_pressed(egui::Key::Enter));
        if expired
            && self.focus == Some(input.id)
            && ui.memory(|memory| memory.focused().is_none_or(|id| id == input.id))
        {
            cancel.request_focus();
            control_focus::reveal(ui, cancel);
        } else if enter {
            let target = if ready && !pending_action::repeated_activation(ui) {
                apply
            } else {
                input
            };
            target.request_focus();
            control_focus::reveal(ui, target);
        }
        self.focus = ui.memory(|memory| memory.focused().filter(|id| controls.contains(id)));
        !enter && !pending_action::repeated_activation(ui)
    }

    fn edit(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        choices: &OcrChoices,
        theme: Theme,
        editor: &mut AgeEditor,
        expired: bool,
    ) -> bool {
        let input = self.field(ui, catalogue, !editor.pending() && !expired);
        let decision = self.decision(choices).unwrap_or_else(|message| {
            manual_input::Issue::new(input.id, message).show(
                ui,
                catalogue,
                theme,
                Some(self.target.0),
            );
            None
        });
        let save = match decision {
            Some(OcrDecision::CorrectPrice(_, None) | OcrDecision::CorrectStock(_, None)) => {
                Message::HomeOcrClearAmount
            }
            _ => Message::HomeOcrSaveAmount,
        };
        let apply = pending_action::guarded(
            ui,
            catalogue.label(save),
            !expired && decision.is_some(),
            editor.pending(),
        );
        let cancel = ui.add_enabled(
            !editor.pending(),
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::HomeOcrCancelAmount),
            ))
            .wrap(),
        );
        control_focus::retain(ui, &apply);
        control_focus::retain(ui, &cancel);
        if editor.pending() {
            self.focus = apply.has_focus().then_some(apply.id);
            return false;
        }
        if !self.interaction(ui, &input, &apply, &cancel, decision.is_some(), expired) {
            return false;
        }
        if cancel.clicked() || pending_action::escaped(ui, [input.id, apply.id, cancel.id]) {
            self.focus = Some(cancel.id);
            return true;
        }
        if apply.clicked()
            && !expired
            && let Some(decision) = decision
        {
            editor.request = Some(decision);
            apply.request_focus();
            self.focus = Some(apply.id);
            ui.ctx().request_repaint();
        }
        false
    }
}
