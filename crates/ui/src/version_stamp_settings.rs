// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-minute version freshness for imported images.

use crate::api::model::{SettingsCommand, UserAction};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Button, Ui};
use tallyline_egui::{NumericField, NumericUnit, TypeStyle};
use tallyline_workflows::api::model::VersionStampMaxAge;

#[derive(Default)]
pub(crate) struct Editor {
    input: Option<String>,
    invalid: bool,
}

impl Editor {
    fn candidate(&self) -> Option<VersionStampMaxAge> {
        let text = self.input.as_deref()?.trim();
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        VersionStampMaxAge::new(text.parse().ok()?)
    }

    fn edit(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        saved: VersionStampMaxAge,
    ) -> Option<VersionStampMaxAge> {
        let input = self
            .input
            .get_or_insert_with(|| saved.minutes().to_string());
        let field = ui.add(NumericField {
            id_salt: "settings-version-stamp",
            label: catalogue.label(Message::SettingsVersionAge),
            value: input,
            unit: NumericUnit::Minutes,
        });
        if field.changed() {
            self.invalid = false;
        }
        let save = ui.add(
            Button::new(tallyline_egui::button_text(
                catalogue.label(Message::SettingsVersionSave),
            ))
            .wrap(),
        );
        control_focus::retain(ui, &save);
        if save.clicked() {
            if let Some(age) = self.candidate() {
                self.invalid = false;
                return Some(age);
            }
            self.invalid = true;
            field.request_focus();
        }
        if self.invalid {
            let text = catalogue.label(Message::SettingsVersionInvalid);
            ui.ctx().accesskit_node_builder(field.id, |node| {
                node.set_invalid(egui::accesskit::Invalid::True);
                node.set_description(text);
            });
            let error = crate::diagnostics::status(ui, text);
            control_focus::retain_with(ui, &field, error);
        } else {
            control_focus::retain(ui, &field);
        }
        None
    }
}

pub(crate) fn show(
    ui: &mut Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsVersionTitle)));
    ui.label(catalogue.label(Message::SettingsVersionHint));
    let saved = state.settings().version_stamp_max_age();
    ui.label(catalogue.numbered(Message::SettingsVersionSaved, saved.minutes()));
    let age = ui
        .add_enabled_ui(state.ready() && !state.busy(), |ui| {
            state.version_stamp_editor.edit(ui, catalogue, saved)
        })
        .inner;
    age.filter(|&value| value != saved)
        .and_then(|value| state.act(UserAction::ChangeVersionStampMaxAge(value)))
        .into_iter()
        .collect()
}
