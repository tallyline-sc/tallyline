// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard completion and inline error relationships for manual fields.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::manual_frame::ManualFrame;
use crate::number_text::DecimalInput;
use egui::accesskit::{Invalid, Live};
use std::fmt::Display;
use tallyline_egui::{NumericUnit, Theme, symbols};
use tallyline_reporting::api::ManualEdit;
use tallyline_shared_kernel::api::model::CommodityId;

const FIELD_WIDTH: f32 = 130.0;

pub(crate) struct Input {
    pub(crate) response: egui::Response,
    commit: bool,
}

impl Input {
    pub(crate) fn accessible_id(&self, ui: &egui::Ui) -> Option<egui::Id> {
        ui.ctx()
            .has_accesskit_node(self.response.id)
            .then_some(self.response.id)
    }

    pub(crate) fn record(
        self,
        ui: &egui::Ui,
        frame: &mut ManualFrame,
        parsed: Result<ManualEdit, ()>,
        message: Message,
    ) -> Option<Issue> {
        crate::control_focus::retain(ui, &self.response);
        frame.editing |= self.response.has_focus();
        let issue = self.validate(ui, parsed, message, |edit| frame.edits.push(edit));
        frame.invalid |= issue.is_some();
        issue
    }

    pub(crate) fn validate<T>(
        &self,
        ui: &egui::Ui,
        parsed: Result<T, ()>,
        message: Message,
        accept: impl FnOnce(T),
    ) -> Option<Issue> {
        let marker = self.response.id.with("manual-invalid");
        let flagged = ui.data(|data| data.get_temp::<bool>(marker).unwrap_or_default());
        if let Ok(edit) = parsed {
            if flagged {
                ui.data_mut(|data| data.remove::<bool>(marker));
            }
            if self.commit {
                accept(edit);
            }
            return None;
        }
        if !flagged {
            if self.response.has_focus() {
                return None;
            }
            ui.data_mut(|data| data.insert_temp(marker, true));
        }
        Some(Issue::new(self.response.id, message))
    }
}

pub(crate) struct Issue {
    field: egui::Id,
    message: Message,
}

impl Issue {
    pub(crate) fn new(field: egui::Id, message: Message) -> Self {
        Self { field, message }
    }

    pub(crate) fn show(
        self,
        ui: &mut egui::Ui,
        catalogue: &Catalogue,
        theme: Theme,
        commodity: Option<CommodityId>,
    ) {
        let text = match commodity {
            Some(id) => catalogue.manual_commodity(self.message, id),
            None => catalogue.label(self.message).to_owned(),
        };
        let error = ui
            .push_id(self.field, |ui| {
                crate::status_line::show(ui, &text, symbols::ALERT_CIRCLE, "critical-fg", theme)
            })
            .inner;
        ui.ctx().accesskit_node_builder(self.field, |node| {
            node.set_invalid(Invalid::True);
            node.set_error_message(error.id.accesskit_id());
        });
        ui.ctx()
            .accesskit_node_builder(error.id, |node| node.set_live(Live::Polite));
    }
}

fn finish_input(ui: &egui::Ui, response: egui::Response, cancel: impl FnOnce()) -> Input {
    let leaving = ui.is_enabled()
        && response.lost_focus()
        && ui.memory(|memory| memory.allows_interaction(ui.layer_id()));
    let cancelled = leaving
        && ui.memory(|memory| memory.had_focus_last_frame(response.id))
        && ui.input(|events| events.modifiers.is_none() && events.key_pressed(egui::Key::Escape));
    if cancelled {
        cancel();
        ui.ctx().request_repaint();
    }
    Input {
        response,
        commit: leaving && !cancelled,
    }
}

pub(crate) fn field<T: Display>(
    ui: &mut egui::Ui,
    input: &mut String,
    stored: impl FnOnce() -> Option<T>,
    id_salt: &str,
    label: String,
) -> Input {
    ui.allocate_ui_with_layout(
        egui::vec2(FIELD_WIDTH, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.label(&label);
            let response = ui.add(
                egui::TextEdit::singleline(input)
                    .desired_width(FIELD_WIDTH)
                    .id_salt(id_salt),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &label));
            finish_input(ui, response, || {
                *input = stored().map(|value| value.to_string()).unwrap_or_default();
            })
        },
    )
    .inner
}

pub(crate) fn numeric_field<T: Display>(
    ui: &mut egui::Ui,
    input: &mut DecimalInput,
    stored: impl FnOnce() -> Option<T>,
    catalogue: &Catalogue,
    id_salt: &str,
    unit: NumericUnit,
    label: String,
) -> Input {
    let response = input.show(ui, catalogue, id_salt, &label, unit);
    finish_input(ui, response, || *input = DecimalInput::new(stored()))
}
