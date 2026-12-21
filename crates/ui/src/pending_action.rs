// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Focus-preserving keyboard actions for single outstanding requests.

use egui::{Button, Id, Sense, Ui};

pub(crate) fn clicked(ui: &mut Ui, label: &str, pending: bool, descriptions: &[Id]) -> bool {
    let trigger = button(ui, label, pending, descriptions);
    crate::control_focus::retain(ui, &trigger);
    trigger.clicked() && !pending
}

pub(crate) fn guarded(ui: &mut Ui, label: &str, enabled: bool, pending: bool) -> egui::Response {
    if !enabled && !pending {
        return ui.add_enabled(
            false,
            Button::new(tallyline_egui::button_text(label)).wrap(),
        );
    }
    button(ui, label, pending, &[])
}

pub(crate) fn button(
    ui: &mut Ui,
    label: &str,
    pending: bool,
    descriptions: &[Id],
) -> egui::Response {
    let mut button = Button::new(tallyline_egui::button_text(label)).wrap();
    if pending {
        button = button.sense(Sense::focusable_noninteractive());
    }
    let trigger = ui.add(button);
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        for description in descriptions {
            node.push_described_by(description.accesskit_id());
        }
        if pending {
            node.set_busy();
            node.set_disabled();
        }
    });
    trigger
}

pub(crate) fn repeated_activation(ui: &Ui) -> bool {
    ui.input(|events| {
        events.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Enter | egui::Key::Space,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

pub(crate) fn escaped(ui: &Ui, controls: [Id; 3]) -> bool {
    ui.is_enabled()
        && ui.input(|events| events.modifiers.is_none() && events.key_pressed(egui::Key::Escape))
        && ui.memory(|memory| {
            memory.allows_interaction(ui.layer_id())
                && controls
                    .into_iter()
                    .any(|id| memory.had_focus_last_frame(id))
        })
}
