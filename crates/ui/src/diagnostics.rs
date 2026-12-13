// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit local preview and passive masked results for the Help menu.

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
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
    Ready(DiagnosticPreview),
    Failed,
}

impl Diagnostics {
    pub(crate) fn enter(&mut self) {
        self.focus = true;
    }

    pub(crate) fn invalidate(&mut self) {
        self.state = if self.pending() {
            Preview::Discarding
        } else {
            Preview::Idle
        };
    }

    fn pending(&self) -> bool {
        matches!(self.state, Preview::Waiting | Preview::Discarding)
    }

    pub(crate) fn receive(&mut self, result: Result<DiagnosticPreview, DiagnosticExportFailure>) {
        match self.state {
            Preview::Waiting => self.state = result.map_or(Preview::Failed, Preview::Ready),
            Preview::Discarding => self.state = Preview::Idle,
            Preview::Idle | Preview::Ready(_) | Preview::Failed => {}
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, shell: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::MenuDiagnostics)));
    ui.label(catalogue.label(Message::MenuDiagnosticsScope));
    let enabled = shell.ready() && !shell.busy() && shell.credentials().can_preview();
    let trigger = ui
        .push_id(Message::MenuPreview, |ui| {
            ui.add_enabled(
                enabled,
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
    match &shell.diagnostics.state {
        Preview::Idle => {}
        Preview::Waiting | Preview::Discarding => {
            status(ui, catalogue.label(Message::MenuPreviewPending))
        }
        Preview::Failed => status(ui, catalogue.label(Message::MenuPreviewFailed)),
        Preview::Ready(preview) => {
            status(ui, catalogue.label(Message::MenuAttachmentWarning));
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
    }
}

fn status(ui: &mut egui::Ui, message: &str) {
    let response = ui.label(message);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}
