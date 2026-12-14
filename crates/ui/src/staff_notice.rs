// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive, length-capped UEX commodity notices for the shell and editor.

use egui::{Label, Ui};
use tallyline_egui::{Theme, TypeStyle};
use tallyline_reference_data::api::model::ReferenceSnapshot;

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;

fn text(snapshot: &ReferenceSnapshot) -> Option<&str> {
    snapshot
        .parameters()?
        .staff_notification()
        .filter(|value| !value.trim().is_empty())
}

pub(crate) fn summary(ui: &mut Ui, state: &ShellState, catalogue: &Catalogue) {
    let Some(notice) = state.reference_snapshot().and_then(text) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.add(
            Label::new(
                TypeStyle::UI_SMALL.text(catalogue.label(Message::ReferenceStaffNotification)),
            )
            .extend(),
        );
        ui.add(
            Label::new(TypeStyle::UI_SMALL.text(notice))
                .selectable(false)
                .truncate()
                .show_tooltip_when_elided(false),
        );
    });
}

pub(crate) fn banner(
    ui: &mut Ui,
    snapshot: &ReferenceSnapshot,
    environment: &str,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(notice) = text(snapshot) else {
        return;
    };
    ui.add(tallyline_egui::Panel {
        theme,
        content: &mut |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    TypeStyle::BODY_STRONG
                        .text(catalogue.label(Message::ReferenceStaffNotification)),
                );
                ui.label(TypeStyle::UI_SMALL.text(environment));
            });
            ui.add(
                Label::new(TypeStyle::BODY.text(notice))
                    .selectable(false)
                    .wrap(),
            );
        },
    });
}
