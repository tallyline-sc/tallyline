// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole source-pixel inputs for manual perspective correction.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use crate::panel_inspection::{self, CornerForm, InspectionFailure};
use egui::accesskit::{Invalid, Live, Role};
use egui::{Id, TextEdit, Ui, UiBuilder};
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::model::PanelRefusal;

const SHOP: [[Message; 2]; 4] = [
    [Message::AttachmentShopTlX, Message::AttachmentShopTlY],
    [Message::AttachmentShopTrX, Message::AttachmentShopTrY],
    [Message::AttachmentShopBrX, Message::AttachmentShopBrY],
    [Message::AttachmentShopBlX, Message::AttachmentShopBlY],
];
const LOCATION: [[Message; 2]; 4] = [
    [
        Message::AttachmentLocationTlX,
        Message::AttachmentLocationTlY,
    ],
    [
        Message::AttachmentLocationTrX,
        Message::AttachmentLocationTrY,
    ],
    [
        Message::AttachmentLocationBrX,
        Message::AttachmentLocationBrY,
    ],
    [
        Message::AttachmentLocationBlX,
        Message::AttachmentLocationBlY,
    ],
];

pub(crate) fn show(ui: &mut Ui, catalogue: &Catalogue, form: &mut CornerForm) {
    let id = ui.make_persistent_id("inspection-input");
    let caption = ui.label(catalogue.label(Message::AttachmentPanelFile));
    let file = ui
        .add(
            TextEdit::singleline(&mut form.source)
                .id(id.with(Message::AttachmentPanelFile))
                .desired_width(ui.available_width()),
        )
        .labelled_by(caption.id);
    if std::mem::take(&mut form.focus_file) {
        file.request_focus();
    }
    control_focus::retain_labelled(ui, &file, &caption);
    if file.changed() {
        form.pending = None;
        form.clear_result();
    }
}

pub(crate) fn coordinates_input(ui: &mut Ui, catalogue: &Catalogue, form: &mut CornerForm) {
    let id = ui.make_persistent_id("inspection-input");
    let hint = ui.label(catalogue.label(Message::AttachmentHeaderHelp));
    let header = Message::AttachmentHeaderBottom;
    if std::mem::take(&mut form.focus_header) {
        ui.memory_mut(|memory| memory.request_focus(id.with(header)));
    }
    let mut changed = input(ui, catalogue, id, header, &mut form.header);
    ui.ctx().accesskit_node_builder(id.with(header), |node| {
        node.push_described_by(hint.id.accesskit_id())
    });
    changed |= outline(
        ui,
        catalogue,
        id,
        Message::AttachmentPanelLocation,
        LOCATION,
        &mut form.location,
    );
    changed |= outline(
        ui,
        catalogue,
        id,
        Message::AttachmentPanelShop,
        SHOP,
        &mut form.shop,
    );
    if changed {
        form.pending = None;
        form.clear_result();
    }
}

fn outline(
    ui: &mut Ui,
    catalogue: &Catalogue,
    id: Id,
    title: Message,
    labels: [[Message; 2]; 4],
    points: &mut [[String; 2]; 4],
) -> bool {
    let label = catalogue.label(title);
    let mut changed = false;
    ui.scope_builder(
        UiBuilder::new()
            .scope_id(id.with(title))
            .accessibility_role(Role::Group)
            .accessibility_label(label),
        |ui| {
            ui.label(TypeStyle::HEADING_3.text(label));
            for (pair, point) in labels.into_iter().zip(points) {
                ui.horizontal_wrapped(|ui| {
                    for (key, value) in pair.into_iter().zip(point) {
                        changed |= input(ui, catalogue, id, key, value);
                    }
                });
            }
        },
    );
    changed
}

fn input(ui: &mut Ui, catalogue: &Catalogue, id: Id, key: Message, raw: &mut String) -> bool {
    let caption = ui.label(catalogue.label(key));
    let field = ui
        .add(
            TextEdit::singleline(raw)
                .id(id.with(key))
                .desired_width(ui.spacing().text_edit_width.min(ui.available_width()))
                .char_limit(panel_inspection::MAX_DIGITS + 1),
        )
        .labelled_by(caption.id);
    control_focus::retain_labelled(ui, &field, &caption);
    let header = key == Message::AttachmentHeaderBottom;
    let marker = field.id.with("edited");
    if field.changed() || field.lost_focus() {
        ui.data_mut(|data| data.insert_temp(marker, true));
    }
    if ui.data(|data| data.get_temp::<bool>(marker).unwrap_or_default())
        && panel_inspection::pixel(raw).is_none_or(|value| header && value == 0)
    {
        let key = if header {
            Message::AttachmentInvalidHeader
        } else {
            Message::AttachmentInvalidPixel
        };
        let issue = ui.label(catalogue.label(key));
        link(ui, field.id, issue.id);
        ui.ctx()
            .accesskit_node_builder(issue.id, |node| node.set_live(Live::Polite));
    }
    field.changed()
}

fn link(ui: &Ui, field: Id, issue: Id) {
    ui.ctx().accesskit_node_builder(field, |node| {
        node.set_invalid(Invalid::True);
        node.set_error_message(issue.accesskit_id());
    });
}

fn coordinates() -> impl Iterator<Item = Message> {
    LOCATION.into_iter().chain(SHOP).flatten()
}

pub(crate) fn link_failure(ui: &Ui, failure: InspectionFailure, error: Id) {
    let id = ui.make_persistent_id("inspection-input");
    match failure {
        InspectionFailure::Source(_) => link(ui, id.with(Message::AttachmentPanelFile), error),
        InspectionFailure::Selection(PanelRefusal::PrivacyExtent) => {
            link(ui, id.with(Message::AttachmentHeaderBottom), error)
        }
        InspectionFailure::Selection(
            PanelRefusal::Geometry | PanelRefusal::OutputLimit | PanelRefusal::SamplingLimit,
        ) => {
            for key in coordinates().chain([Message::AttachmentHeaderBottom]) {
                link(ui, id.with(key), error);
            }
        }
        InspectionFailure::OriginalChanged
        | InspectionFailure::OriginalMissing
        | InspectionFailure::Unavailable => (),
    }
}

pub(crate) fn clear(ui: &Ui) {
    let id = ui.make_persistent_id("inspection-input");
    ui.data_mut(|data| {
        for key in coordinates().chain([
            Message::AttachmentPanelFile,
            Message::AttachmentHeaderBottom,
        ]) {
            data.remove::<egui::text_edit::TextEditState>(id.with(key));
            data.remove::<bool>(id.with(key).with("edited"));
        }
    });
}
