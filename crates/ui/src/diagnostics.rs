// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local preview and independent public connection test in the Help menu.

use crate::api::model::LocalCommand;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::diagnostic_form::ExportForm;
use egui::accesskit::{Live, Role};
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::{DiagnosticExportFailure, DiagnosticPreview};

#[derive(Default)]
pub(crate) struct Diagnostics {
    focus: bool,
    state: Preview,
}

#[derive(Default)]
enum Preview {
    #[default]
    Idle,
    Waiting,
    Discarding,
    Ready(DiagnosticPreview, ExportForm),
    Failed,
    Saving(Option<LocalCommand>),
    Saved,
    SaveFailed,
}

impl Diagnostics {
    pub(crate) fn enter(&mut self) {
        self.focus = true;
    }

    pub(crate) fn invalidate(&mut self) {
        match self.state {
            Preview::Waiting | Preview::Discarding => self.state = Preview::Discarding,
            Preview::Saving(_) | Preview::Saved | Preview::SaveFailed => {}
            Preview::Idle | Preview::Ready(..) | Preview::Failed => self.state = Preview::Idle,
        }
    }

    fn saving(&self) -> bool {
        matches!(self.state, Preview::Saving(_))
    }

    fn pending(&self) -> bool {
        matches!(self.state, Preview::Waiting | Preview::Discarding) || self.saving()
    }

    pub(crate) fn receive(&mut self, result: Result<DiagnosticPreview, DiagnosticExportFailure>) {
        match self.state {
            Preview::Waiting => {
                self.state = result.map_or(Preview::Failed, |preview| {
                    Preview::Ready(preview, ExportForm::default())
                })
            }
            Preview::Discarding => self.state = Preview::Idle,
            Preview::Idle
            | Preview::Ready(..)
            | Preview::Failed
            | Preview::Saving(_)
            | Preview::Saved
            | Preview::SaveFailed => {}
        }
    }

    fn confirm(&mut self) {
        if let Preview::Ready(preview, form) = std::mem::take(&mut self.state) {
            self.state = Preview::Saving(Some(LocalCommand::SaveDiagnostics {
                directory: form.directory,
                export: preview.confirm_public_attachment_warning(),
            }));
        }
    }

    pub(crate) fn saved(&mut self, result: Result<(), DiagnosticExportFailure>) {
        if matches!(self.state, Preview::Saving(None)) {
            self.state = if result.is_ok() {
                Preview::Saved
            } else {
                Preview::SaveFailed
            };
        }
    }
}

impl ShellState {
    /// Drains the confirmed local export once for delivery to the file worker.
    pub fn take_diagnostic_export(&mut self) -> Option<LocalCommand> {
        if let Preview::Saving(command) = &mut self.diagnostics.state {
            command.take()
        } else {
            None
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, shell: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::MenuDiagnostics)));
    preview(ui, shell, catalogue);
    ui.separator();
    let id = ui.make_persistent_id(Message::MenuConnectionTest);
    ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
        shell.connection_test.show(ui, catalogue);
        if let Some(message) = shell.connection_test.message(catalogue) {
            status(ui, &message);
        }
    });
    ui.separator();
    if shell.ready() {
        shell
            .panel_check
            .show(ui, catalogue, shell.ocr_save.pending());
    } else {
        shell.panel_check.unavailable(ui, catalogue);
    }
}

fn preview(ui: &mut egui::Ui, shell: &mut ShellState, catalogue: &Catalogue) {
    ui.label(catalogue.label(Message::MenuDiagnosticsScope));
    let enabled = shell.ready() && !shell.busy() && shell.credentials().can_preview();
    let trigger = ui
        .push_id(Message::MenuPreview, |ui| {
            ui.add_enabled(
                enabled && !shell.diagnostics.saving(),
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::MenuPreview),
                ))
                .wrap(),
            )
        })
        .inner;
    if std::mem::take(&mut shell.diagnostics.focus) {
        trigger.request_focus();
    }
    crate::control_focus::reveal(ui, &trigger);
    if trigger.clicked() && !shell.diagnostics.pending() {
        let display = shell.settings().display_preferences();
        shell.credentials_mut().request_preview(display);
        shell.diagnostics.state = Preview::Waiting;
    }
    let message = match &mut shell.diagnostics.state {
        Preview::Idle => return,
        Preview::Waiting | Preview::Discarding => Message::MenuPreviewPending,
        Preview::Failed => Message::MenuPreviewFailed,
        Preview::Saving(_) => Message::MenuExportSaving,
        Preview::Saved => Message::MenuExportSaved,
        Preview::SaveFailed => Message::MenuExportFailed,
        Preview::Ready(preview, form) => {
            let warning = status(ui, catalogue.label(Message::MenuAttachmentWarning));
            documents(ui, preview);
            if form.show(ui, catalogue, enabled) {
                shell.diagnostics.confirm();
                ui.scroll_to_rect_animation(
                    warning,
                    Some(egui::Align::Min),
                    egui::style::ScrollAnimation::none(),
                );
            }
            return;
        }
    };
    status(ui, catalogue.label(message));
}

fn documents(ui: &mut egui::Ui, preview: &DiagnosticPreview) {
    for entry in preview.entries() {
        let label = ui.label(TypeStyle::BODY_STRONG.text(entry.name()));
        let mut text = entry.text();
        let response = ui
            .add(
                egui::TextEdit::multiline(&mut text)
                    .id(ui.make_persistent_id(entry.name()))
                    .desired_rows(1)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(Role::Document);
            node.set_read_only();
        });
        crate::control_focus::retain(ui, &response);
    }
}

pub(crate) fn status(ui: &mut egui::Ui, message: &str) -> egui::Rect {
    let response = ui.label(message);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
    response.rect
}
