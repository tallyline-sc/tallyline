// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local terminal outline controls and separate unconfirmed panel views.

use crate::api::{Catalogue, ShellState};
use crate::attachment_controls::{self, status};
use crate::catalogue::Message;
use crate::control_focus;
use crate::inspection_ticket::InspectionSequence;
use crate::manual_editor::ManualCommand;
use crate::panel_inspection::{CornerForm, InspectionFailure};
use crate::panel_reading::PanelContext;
use egui::{Button, Ui};
use tallyline_workflows::api::model::PanelRefusal;

impl CornerForm {
    fn response(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        context: PanelContext,
        sequence: &mut InspectionSequence,
    ) {
        if self.pending.is_some() {
            status(ui, catalogue, Message::AttachmentInspectWaiting);
            return;
        }
        match &self.result {
            None => (),
            Some(Err(failure)) => {
                let error = status(ui, catalogue, failure_key(*failure));
                crate::outline_fields::link_failure(ui, *failure, error);
            }
            Some(Ok(pair)) => {
                crate::panel_display::show(
                    ui,
                    catalogue,
                    &mut self.views,
                    pair.location().raster(),
                    pair.shop().raster(),
                    |ui, shop| {
                        status(ui, catalogue, Message::AttachmentInspectReady);
                        context.show(ui, catalogue, pair, sequence, &mut self.readings, shop);
                    },
                );
            }
        }
    }
}

fn failure_key(failure: InspectionFailure) -> Message {
    match failure {
        InspectionFailure::Source(error) => attachment_controls::failure_key(error),
        InspectionFailure::Selection(PanelRefusal::Geometry) => Message::AttachmentInspectGeometry,
        InspectionFailure::Selection(PanelRefusal::PrivacyExtent) => {
            Message::AttachmentInspectMasked
        }
        InspectionFailure::Selection(PanelRefusal::OutputLimit | PanelRefusal::SamplingLimit) => {
            Message::AttachmentInspectLimit
        }
        InspectionFailure::OriginalChanged => Message::QueueCaptureOriginalChanged,
        InspectionFailure::OriginalMissing => Message::QueueCaptureOriginalMissing,
        InspectionFailure::Unavailable => Message::AttachmentInspectUnavailable,
    }
}

pub(crate) fn show(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue) -> bool {
    let context = PanelContext::from_state(state);
    let editor = state.manual_mut();
    let enabled = editor.ready && !editor.busy;
    let inspector = &mut editor.inspector;
    let Some(form) = &mut inspector.form else {
        let button = Button::new(tallyline_egui::button_text(
            catalogue.label(Message::AttachmentOpenPanels),
        ))
        .wrap();
        let open = ui.add_enabled(enabled, button);
        if std::mem::take(&mut inspector.focus_button) {
            open.request_focus();
        }
        control_focus::retain(ui, &open);
        if open.clicked() {
            inspector.form = Some(CornerForm {
                focus_file: true,
                ..Default::default()
            });
        }
        return inspector.active();
    };
    ui.label(catalogue.label(Message::AttachmentInspectOnly));
    ui.label(catalogue.label(Message::AttachmentPanelHelp));
    crate::outline_fields::show(ui, catalogue, form);
    let valid_source = enabled && !form.source.trim().is_empty();
    match form.controls(
        ui,
        catalogue,
        context,
        &mut inspector.sequence,
        valid_source,
    ) {
        CornerAction::Close => {
            inspector.form = None;
            inspector.focus_button = true;
        }
        CornerAction::Preview(ticket, selection) => {
            let path = std::path::PathBuf::from(&form.source);
            let request = crate::panel_inspection::PanelInspection::new(ticket, path, selection);
            editor.queue(ManualCommand::Inspect(request));
        }
        CornerAction::None => (),
    }
    true
}

pub(crate) enum CornerAction {
    Close,
    Preview(
        crate::inspection_ticket::InspectionTicket,
        tallyline_workflows::api::model::ManualPanels,
    ),
    None,
}

impl CornerForm {
    pub(crate) fn controls(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        context: PanelContext,
        sequence: &mut InspectionSequence,
        enabled: bool,
    ) -> CornerAction {
        crate::outline_fields::coordinates_input(ui, catalogue, self);
        let valid = self.selection().is_some();
        let waiting = self.pending.is_some();
        // A reply can arrive after the discard action was shown but before its click is read.
        let discard = std::mem::replace(&mut self.discard_shown, waiting);
        let label = if waiting {
            Message::AttachmentIgnorePanels
        } else {
            Message::AttachmentInspectPanels
        };
        let run = attachment_controls::named_action(
            ui,
            catalogue,
            Message::AttachmentInspectPanels,
            label,
            waiting || (enabled && valid),
        );
        if attachment_controls::action(ui, catalogue, Message::AttachmentClosePanels, true) {
            crate::outline_fields::clear(ui);
            return CornerAction::Close;
        }
        if !run {
            self.response(ui, catalogue, context, sequence);
        } else if discard || waiting {
            self.pending = None;
            self.clear_result();
        } else if let Some((ticket, selection)) = self.begin(sequence) {
            return CornerAction::Preview(ticket, selection);
        }
        CornerAction::None
    }
}
