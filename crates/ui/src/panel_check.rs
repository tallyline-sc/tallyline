// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One explicit local check, separate from support exports and public requests.

use crate::api::model::LocalCommand;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::{control_focus, diagnostics, pending_action};
use egui::{Ui, UiBuilder, accesskit};
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::model::{PanelCopyFailure, PanelUsage};

#[derive(Default)]
pub(crate) enum PanelCheck {
    #[default]
    Idle,
    Requested,
    Waiting,
    Stale,
    Failed,
    Finished(PanelUsage),
}

impl ShellState {
    /// Drains the file-size check exactly once while its result is outstanding.
    pub fn take_panel_usage(&mut self) -> Option<LocalCommand> {
        if matches!(self.panel_check, PanelCheck::Requested) {
            self.panel_check = PanelCheck::Waiting;
            Some(LocalCommand::CheckPanelUsage)
        } else {
            None
        }
    }
}

impl PanelCheck {
    pub(crate) fn pending(&self) -> bool {
        matches!(self, Self::Requested | Self::Waiting)
    }

    pub(crate) fn invalidate(&mut self) {
        if matches!(self, Self::Finished(_)) {
            *self = Self::Stale;
        }
    }

    pub(crate) fn stopped(&mut self) {
        *self = Self::Failed;
    }

    pub(crate) fn receive(&mut self, result: Result<PanelUsage, PanelCopyFailure>) {
        if matches!(self, Self::Waiting) {
            *self = result.map_or(Self::Failed, Self::Finished);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, catalogue: &Catalogue, saving: bool) {
        let title = catalogue.label(Message::MenuPanelTitle);
        ui.scope_builder(
            UiBuilder::new()
                .id_salt(Message::MenuPanelTitle)
                .accessibility_role(accesskit::Role::Region)
                .accessibility_label(title),
            |ui| {
                ui.heading(TypeStyle::HEADING_2.text(title));
                let scope = ui.label(catalogue.label(Message::MenuPanelScope));
                let pending = self.pending() || saving;
                let label = catalogue.label(Message::MenuPanelCheck);
                if pending_action::clicked(ui, label, pending, &[scope.id]) {
                    *self = Self::Requested;
                }
                if saving {
                    diagnostics::status(ui, catalogue.label(Message::QueueSaveWaiting));
                } else {
                    self.display(ui, catalogue);
                }
            },
        );
    }

    pub(crate) fn unavailable(&self, ui: &mut Ui, catalogue: &Catalogue) {
        if matches!(self, Self::Failed) {
            diagnostics::status(ui, catalogue.label(Message::MenuPanelFailed));
        }
    }

    fn display(&self, ui: &mut Ui, catalogue: &Catalogue) {
        match self {
            Self::Idle => {}
            Self::Stale => {
                diagnostics::status(ui, catalogue.label(Message::MenuPanelStale));
            }
            Self::Requested | Self::Waiting => {
                diagnostics::status(ui, catalogue.label(Message::MenuPanelWaiting));
            }
            Self::Failed => {
                diagnostics::status(ui, catalogue.label(Message::MenuPanelFailed));
            }
            Self::Finished(usage) => {
                diagnostics::status(ui, &catalogue.panel_summary(usage));
                for (key, group) in [
                    (Message::MenuPanelOpen, usage.open),
                    (Message::MenuPanelUnassigned, usage.unassigned),
                    (Message::MenuPanelPending, usage.pending),
                ] {
                    let text = catalogue.panel_size(key, group);
                    let response = ui.add(
                        egui::Label::new(TypeStyle::BODY.text(text))
                            .wrap()
                            .sense(egui::Sense::focusable_noninteractive()),
                    );
                    control_focus::retain(ui, &response);
                }
                if usage.unassigned.files > 0 || usage.pending.files > 0 {
                    ui.label(catalogue.label(Message::MenuPanelRetained));
                }
            }
        }
    }
}
