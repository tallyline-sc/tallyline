// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draft filters for confirmed session folders.

use super::filter_form::{Drafts, Edit, FilterForm, Target};
use super::{controls, cutoff};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::accesskit::Role;
use egui::{Id, Key, Ui, UiBuilder};
use tallyline_egui::TypeStyle;
use tallyline_shared_kernel::api::model::FolderLocation;

pub(super) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    location: &FolderLocation,
    number: usize,
    drafts: &mut Drafts,
) -> Option<Edit> {
    let focus = drafts.take_focus(location);
    let id = ui.make_persistent_id(Message::SettingsFolderEditFilters);
    let Some(form) = drafts.get_mut(location) else {
        return ui
            .scope_builder(UiBuilder::new().scope_id(id), |ui| {
                let edit =
                    controls::button(ui, catalogue, Message::SettingsFolderEditFilters, number);
                if focus == Some(Target::Edit) {
                    edit.request_focus();
                    control_focus::retain(ui, &edit);
                }
                edit.clicked().then_some(Edit::Open)
            })
            .inner;
    };
    let title = catalogue.numbered(Message::SettingsFolderFilters, number);
    ui.scope_builder(
        UiBuilder::new()
            .scope_id(id.with(form.generation))
            .accessibility_role(Role::Group)
            .accessibility_label(&title),
        |ui| {
            ui.label(TypeStyle::HEADING_3.text(&title));
            fields(ui, catalogue, form, number, focus)
        },
    )
    .inner
}

fn fields(
    ui: &mut Ui,
    catalogue: &Catalogue,
    form: &mut FilterForm,
    number: usize,
    focus: Option<Target>,
) -> Option<Edit> {
    let types = form.types.input(ui, catalogue);
    let all = ui.checkbox(
        &mut form.any_age,
        catalogue.label(Message::SettingsFolderAnyAge),
    );
    control_focus::retain(ui, &all);
    let hint = form.hint();
    let date = ui
        .add_enabled_ui(!form.any_age, |ui| {
            cutoff::input(
                ui,
                catalogue,
                &mut form.date,
                Message::SettingsFolderEditDate,
                hint,
            )
        })
        .inner;
    let field = &types.extensions;
    let target = |key| if key == Target::Date { &date } else { field };
    if let Some(key) = focus {
        target(key).request_focus();
        control_focus::retain(ui, target(key));
    }
    if field.changed() {
        form.changed(Target::Extensions);
    }
    if all.changed() || date.changed() {
        form.changed(Target::Date);
    }
    if let Some(message) = form.error {
        let error = controls::announce(ui, catalogue.label(message));
        controls::mark_invalid(ui, target(Target::for_error(message)).id, &error);
    }
    cutoff::age_warning(ui, catalogue, [date.id, all.id]);
    actions(
        ui,
        catalogue,
        number,
        [field.id, types.depth.id, all.id, date.id],
    )
}

fn actions(ui: &mut Ui, catalogue: &Catalogue, number: usize, fields: [Id; 4]) -> Option<Edit> {
    let id = ui.make_persistent_id(Message::SettingsFolderApplyFilters);
    let (apply, cancel) = ui
        .scope_builder(UiBuilder::new().scope_id(id), |ui| {
            ui.horizontal_wrapped(|ui| {
                let apply =
                    controls::button(ui, catalogue, Message::SettingsFolderApplyFilters, number);
                let cancel =
                    controls::button(ui, catalogue, Message::SettingsFolderCancelFilters, number);
                (apply, cancel)
            })
            .inner
        })
        .inner;
    let controls = fields.into_iter().chain([apply.id, cancel.id]);
    if cancel.clicked() || escape(ui, controls) {
        return Some(Edit::Cancel);
    }
    apply.clicked().then_some(Edit::Apply)
}

#[must_use]
fn escape(ui: &Ui, controls: impl IntoIterator<Item = Id>) -> bool {
    ui.is_enabled()
        && ui.input(|events| events.modifiers.is_none() && events.key_pressed(Key::Escape))
        && ui.memory(|memory| {
            memory.allows_interaction(ui.layer_id())
                && controls
                    .into_iter()
                    .any(|id| memory.had_focus_last_frame(id))
        })
}
