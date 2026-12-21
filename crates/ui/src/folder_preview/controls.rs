// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessible feedback and numbered session actions.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::accesskit::{Invalid, Live};
use egui::{Button, Id, Response, TextEdit, Ui};

pub(super) fn mark_invalid(ui: &Ui, field: Id, status: &Response) {
    ui.ctx().accesskit_node_builder(field, |node| {
        node.set_invalid(Invalid::True);
        node.set_error_message(status.id.accesskit_id());
        node.push_described_by(status.id.accesskit_id());
    });
}

pub(super) fn announce(ui: &mut Ui, text: &str) -> Response {
    let status = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(status.id, |node| node.set_live(Live::Polite));
    status
}

pub(super) fn button(
    ui: &mut Ui,
    catalogue: &Catalogue,
    message: Message,
    number: usize,
) -> Response {
    let text = catalogue.numbered(message, number);
    let response = ui.add(Button::new(tallyline_egui::button_text(&text)).wrap());
    control_focus::retain(ui, &response);
    response
}

pub(super) fn input(
    ui: &mut Ui,
    value: &mut String,
    title: &str,
    hint: &str,
    max_chars: usize,
) -> Response {
    let label = ui.label(title);
    let field = ui
        .add(
            TextEdit::singleline(value)
                .desired_width(ui.available_width())
                .char_limit(max_chars + 1),
        )
        .labelled_by(label.id);
    control_focus::retain_labelled(ui, &field, &label);
    let hint = ui.label(hint);
    ui.ctx().accesskit_node_builder(field.id, |node| {
        node.push_described_by(hint.id.accesskit_id());
    });
    field
}

pub(super) fn path(ui: &mut Ui, title: &str, path: &std::ffi::OsStr) {
    let label = ui.label(title);
    let path = path.to_string_lossy();
    let input = ui
        .add(
            TextEdit::singleline(&mut path.as_ref())
                .id_salt(Message::SettingsFolderLocation)
                .desired_width(ui.available_width()),
        )
        .labelled_by(label.id);
    control_focus::retain_labelled(ui, &input, &label);
}
