// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard navigation between field labels and the source detail.

use super::comparison;
use super::selection::{Field, Row, Selection};
use crate::api::Catalogue;
use crate::catalogue::Message;
pub(super) use crate::control_focus::reveal_detail;
use egui::{Button, Id, Ui, UiBuilder};

pub(super) fn fields_view(
    ui: &mut Ui,
    catalogue: &Catalogue,
    id: Id,
    row: Row,
    values: &comparison::Values<'_>,
    selected: &mut Option<Selection>,
) -> Option<egui::Response> {
    let mut anchor = None;
    for field in Field::ALL {
        let label = row.label(catalogue, values.label(catalogue, field));
        let active = selected
            .as_ref()
            .is_some_and(|s| s.row == row && s.field == field);
        let scope = UiBuilder::new().scope_id(id.with(field));
        let button = ui
            .scope_builder(scope, |ui| {
                let button = Button::new(tallyline_egui::button_text(&label))
                    .selected(active)
                    .wrap();
                let response = if matches!(row, Row::Original(_)) {
                    egui::Frame::NONE.show(ui, |ui| ui.add(button)).inner
                } else {
                    ui.add(button)
                };
                values.hint(ui, catalogue, &response, field);
                response
            })
            .inner;
        if button.has_focus() || button.clicked() {
            if !active {
                *selected = Some(Selection::new(row, field));
                crate::shell::wake_up(ui.ctx());
            }
            anchor = Some(button);
        } else if active && anchor.is_none() {
            anchor = Some(button);
        }
    }
    anchor
}

pub(crate) fn navigation(
    ui: &mut Ui,
    catalogue: &Catalogue,
    field: &egui::Response,
) -> egui::Response {
    let label = catalogue.label(Message::QueueShopBack);
    let back = ui.add(Button::new(tallyline_egui::button_text(label)).wrap());
    if back.clicked() {
        field.request_focus();
    } else if field.clicked() {
        back.request_focus();
    }
    back
}
