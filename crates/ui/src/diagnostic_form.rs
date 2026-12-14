// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit local destination and acknowledgement for a single preview.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use std::path::Path;

const MAX_DIRECTORY_CHARS: usize = 4096;

#[derive(Default)]
pub(crate) struct ExportForm {
    pub(crate) directory: String,
    acknowledged: bool,
    initialised: bool,
}

impl ExportForm {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, catalogue: &Catalogue, enabled: bool) -> bool {
        let id = ui.make_persistent_id(Message::MenuExportDirectory);
        if !self.initialised {
            ui.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(id));
            self.initialised = true;
        }
        let prompt = ui.label(catalogue.label(Message::MenuExportDirectory));
        let input = ui
            .add(
                egui::TextEdit::singleline(&mut self.directory)
                    .id(id)
                    .desired_width(ui.available_width())
                    .char_limit(MAX_DIRECTORY_CHARS + 1),
            )
            .labelled_by(prompt.id);
        control_focus::retain(ui, &input);
        if input.changed() {
            self.acknowledged = false;
        }
        ui.label(catalogue.label(Message::MenuExportHint));
        let confirm = ui.checkbox(
            &mut self.acknowledged,
            catalogue.label(Message::MenuExportConfirm),
        );
        control_focus::retain(ui, &confirm);
        let save = ui.add_enabled(
            enabled && self.acknowledged && self.valid_directory(),
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::MenuExportSave),
            ))
            .wrap(),
        );
        control_focus::retain(ui, &save);
        save.clicked()
    }

    fn valid_directory(&self) -> bool {
        Path::new(&self.directory).is_absolute()
            && self.directory.chars().count() <= MAX_DIRECTORY_CHARS
            && !self.directory.contains(char::is_control)
    }
}
