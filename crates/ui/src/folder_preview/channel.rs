// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The same channel options for estimates and confirmed folders.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::{control_focus, reference_views};
use egui::accesskit::{Live, Role};
use egui::{CollapsingHeader, EventFilter, Key, Modifiers, TextWrapMode, Ui, UiBuilder};
use std::iter;
use tallyline_capture::api::model::{EnvironmentChoice, FolderEvidence, FrozenAssignment};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};

pub(super) fn target(
    ui: &mut Ui,
    catalogue: &Catalogue,
    number: usize,
    choice: EnvironmentChoice,
    from_path: Option<GameEnvironment>,
    mapping: Option<&EnvironmentMapping>,
) {
    let assignment = destination(choice, from_path, mapping);
    let target = catalogue.folder_target(Message::SettingsFolderDestination, assignment);
    let response = ui.label(catalogue.folder_status(number, &target));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}

pub(super) fn destination(
    choice: EnvironmentChoice,
    from_path: Option<GameEnvironment>,
    mapping: Option<&EnvironmentMapping>,
) -> Option<FrozenAssignment> {
    let evidence = FolderEvidence {
        choice,
        from_path,
        observed_at_capture: None,
    };
    Some(evidence.preview(mapping?))
}

pub(super) fn edit(
    ui: &mut Ui,
    catalogue: &Catalogue,
    number: usize,
    current: EnvironmentChoice,
    detected: Option<GameEnvironment>,
) -> Option<EnvironmentChoice> {
    let title = catalogue.numbered(Message::SettingsFolderEditChannel, number);
    let mut selection = current;
    let header = CollapsingHeader::new(&title)
        .id_salt(Message::SettingsFolderEditChannel)
        .wrap_mode(TextWrapMode::Wrap)
        .show(ui, |ui| {
            ui.label(catalogue.folder_channel(detected));
            group(ui, catalogue, &title, &mut selection);
        });
    control_focus::retain(ui, &header.header_response);
    (selection != current).then_some(selection)
}

pub(super) fn group(
    ui: &mut Ui,
    catalogue: &Catalogue,
    title: &str,
    selection: &mut EnvironmentChoice,
) {
    ui.scope_builder(
        UiBuilder::new()
            .id_salt(Message::SettingsFolderPolicy)
            .accessibility_role(Role::RadioGroup)
            .accessibility_label(title),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                choices(ui, catalogue, selection);
            });
        },
    );
}

pub(super) fn label(catalogue: &Catalogue, choice: EnvironmentChoice) -> &str {
    match choice {
        EnvironmentChoice::Automatic => catalogue.label(Message::SettingsFolderAutomatic),
        EnvironmentChoice::AskEveryImage => catalogue.label(Message::SettingsFolderAsk),
        EnvironmentChoice::Fixed(value) => reference_views::channel_name(value, catalogue),
    }
}

fn choices(ui: &mut Ui, catalogue: &Catalogue, selection: &mut EnvironmentChoice) {
    let mut button = |choice| {
        let response = ui.radio_value(selection, choice, label(catalogue, choice));
        control_focus::retain(ui, &response);
        (choice, response.id)
    };
    let path = button(EnvironmentChoice::Automatic);
    let channels =
        reference_views::CHANNELS.map(|channel| button(EnvironmentChoice::Fixed(channel)));
    let ask = button(EnvironmentChoice::AskEveryImage);
    let options = iter::once(path).chain(channels).chain(iter::once(ask));
    let Some((index, (_, focus))) = options
        .clone()
        .enumerate()
        .find(|(_, (_, id))| ui.memory(|memory| memory.has_focus(*id)))
    else {
        return;
    };
    if !ui.is_enabled() {
        return;
    }
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            focus,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    if let Some(target) = arrow_target(ui, index, options.clone().count())
        && let Some((choice, id)) = options.cycle().nth(target)
    {
        *selection = choice;
        ui.memory_mut(|memory| memory.request_focus(id));
        crate::shell::wake_up(ui.ctx());
    }
}

fn arrow_target(ui: &Ui, index: usize, count: usize) -> Option<usize> {
    ui.input_mut(|input| {
        if input.modifiers != Modifiers::NONE {
            return None;
        }
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        if pressed(Key::ArrowDown) || pressed(Key::ArrowRight) {
            Some(index + 1)
        } else if pressed(Key::ArrowUp) || pressed(Key::ArrowLeft) {
            Some(index.checked_sub(1).unwrap_or(count - 1))
        } else {
            None
        }
    })
}
