// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional UTC cutoff for folder proposals and revisions.

use super::controls;
use super::utc::DATE_TIME_LENGTH;
use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::{Id, Response, Ui};

pub(crate) fn input(
    ui: &mut Ui,
    catalogue: &Catalogue,
    value: &mut String,
    title: Message,
    format: Message,
) -> Response {
    controls::input(
        ui,
        value,
        catalogue.label(title),
        catalogue.label(format),
        DATE_TIME_LENGTH,
    )
}

pub(super) fn age_warning(
    ui: &mut Ui,
    catalogue: &Catalogue,
    controls: impl IntoIterator<Item = Id>,
) {
    let warning = ui.label(catalogue.label(Message::SettingsFolderAge));
    for control in controls {
        ui.ctx().accesskit_node_builder(control, |node| {
            node.push_described_by(warning.id.accesskit_id())
        });
    }
}
