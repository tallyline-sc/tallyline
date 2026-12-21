// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared keyboard controls and messages for local image work.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Button, Ui};
use tallyline_reporting::api::RepositoryError;
use tallyline_workflows::api::{
    ManualAttachmentFailure, ManualAttachmentInputFailure, WorkingCopyFailure,
};

pub(crate) fn status(ui: &mut Ui, catalogue: &Catalogue, key: Message) -> egui::Id {
    let line = ui.label(catalogue.label(key));
    ui.ctx()
        .accesskit_node_builder(line.id, |node| node.set_live(egui::accesskit::Live::Polite));
    line.id
}

pub(crate) fn pixel_input(
    ui: &mut Ui,
    catalogue: &Catalogue,
    key: Message,
    value: &mut u32,
    limit: u32,
) -> egui::Response {
    let caption = ui.label(catalogue.label(key));
    let mut pixels = *value;
    let field = ui
        .add(
            egui::DragValue::new(&mut pixels)
                .speed(1.0)
                .range(0..=limit),
        )
        .labelled_by(caption.id);
    if field.enabled() {
        *value = pixels;
    }
    control_focus::retain_labelled(ui, &field, &caption);
    field
}

pub(crate) fn action(ui: &mut Ui, catalogue: &Catalogue, key: Message, enabled: bool) -> bool {
    named_action(ui, catalogue, key, key, enabled)
}

pub(crate) fn named_action(
    ui: &mut Ui,
    catalogue: &Catalogue,
    id: Message,
    key: Message,
    enabled: bool,
) -> bool {
    button(ui, catalogue, id, key, enabled).clicked()
}

pub(crate) fn button(
    ui: &mut Ui,
    catalogue: &Catalogue,
    id: Message,
    key: Message,
    enabled: bool,
) -> egui::Response {
    let label = tallyline_egui::button_text(catalogue.label(key));
    if ui.layout().main_wrap() && ui.layout().is_horizontal() {
        let padding = 2.0 * ui.spacing().button_padding.x;
        let text = egui::WidgetText::from(label.clone()).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        );
        let remaining = ui.available_size_before_wrap().x;
        if remaining < ui.available_width() && remaining < text.size().x + padding {
            ui.end_row();
        }
    }
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(ui.make_persistent_id(id)),
        |ui| {
            let button = Button::new(label).wrap();
            let response = ui.add_enabled(enabled, button);
            control_focus::retain(ui, &response);
            response
        },
    )
    .inner
}

pub(crate) fn disclosure(ui: &mut Ui, id: egui::Id, text: String, expanded: bool) -> bool {
    disclosure_response(ui, id, text, expanded).clicked()
}

pub(crate) fn disclosure_response(
    ui: &mut Ui,
    id: egui::Id,
    text: String,
    expanded: bool,
) -> egui::Response {
    let response = ui
        .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
            ui.add(egui::Button::new(tallyline_egui::button_text(text)).wrap())
        })
        .inner;
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_expanded(expanded);
    });
    control_focus::retain(ui, &response);
    response
}

pub(crate) fn failure_key(failure: ManualAttachmentFailure) -> Message {
    match failure {
        ManualAttachmentFailure::Report(RepositoryError::Conflict) => Message::AttachmentConflict,
        ManualAttachmentFailure::Report(RepositoryError::Invalid) => {
            Message::AttachmentInvalidRegion
        }
        ManualAttachmentFailure::Report(RepositoryError::AssessmentUnavailable) => {
            Message::ReviewPrecisionUnavailable
        }
        ManualAttachmentFailure::Report(RepositoryError::Unavailable)
        | ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::Unavailable) => {
            Message::AttachmentStorageUnavailable
        }
        ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::MissingOrChanged) => {
            Message::AttachmentMissingOrChanged
        }
        ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::Unconfirmed) => {
            Message::AttachmentPreviewUnconfirmed
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::Hdr) => Message::AttachmentHdr,
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::Unsupported) => {
            Message::AttachmentUnsupported
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::InputLimit) => {
            Message::AttachmentInputLimit
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::SourceReduced) => {
            Message::AttachmentReduced
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::InvalidRegion) => {
            Message::AttachmentInvalidRegion
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::Unavailable) => {
            Message::AttachmentSourceUnavailable
        }
        ManualAttachmentFailure::Input(ManualAttachmentInputFailure::EncodingLimit) => {
            Message::AttachmentEncodingLimit
        }
    }
}
