// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single-column topic panels for existing desktop preferences.

use crate::api::model::{SettingsCommand, UserAction};
use crate::api::{Catalogue, ShellState};
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::model::{Theme, UiScale};

type Section = fn(&mut egui::Ui, &mut ShellState, &Catalogue) -> Vec<SettingsCommand>;

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    ui.heading(TypeStyle::HEADING_1.text(catalogue.text("settings.title")));
    let sections: [(&str, Section); 7] = [
        ("settings.theme", self::show_theme),
        ("settings.ui_scale_percent", show_scale),
        ("settings.stock_title", crate::stock_settings::show),
        ("settings.submission", crate::api::show_submission_settings),
        ("update.title", crate::updates::settings),
        ("reference.mapping", crate::reference_views::show_mapping),
        ("witness.title", crate::game_witness::show),
    ];
    for (key, show) in sections {
        ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(key)
                .accessibility_role(egui::accesskit::Role::Group)
                .accessibility_label(catalogue.text(key)),
            |ui| {
                ui.add(tallyline_egui::Panel {
                    theme,
                    content: &mut |ui| {
                        ui.set_width(ui.available_width());
                        commands.extend(show(ui, state, catalogue));
                    },
                });
            },
        );
        ui.add_space(12.0);
    }
    let done = ui.button(tallyline_egui::button_text(catalogue.text("action.done")));
    crate::control_focus::reveal(ui, &done);
    if done.clicked() {
        state.leave_settings();
    }
    crate::credentials::show(
        ui,
        catalogue.text("credentials.title"),
        state.credentials_mut(),
        catalogue,
        theme,
    );
    commands
}

pub(crate) fn apply_scale(context: &egui::Context, scale: UiScale) {
    context.set_zoom_factor(f32::from(scale.percent()) / 100.0);
}

fn show_scale(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.text("settings.ui_scale_percent")));
    ui.label(catalogue.text("settings.scale_hint"));
    let saved = state.settings().ui_scale();
    let mut commands = Vec::new();
    ui.horizontal_wrapped(|ui| {
        for scale in UiScale::ALL {
            let choice = ui.add_enabled(
                state.ready() && !state.busy(),
                egui::RadioButton::new(saved == scale, format!("{}%", scale.percent())),
            );
            crate::control_focus::reveal(ui, &choice);
            if choice.clicked() {
                if scale == saved {
                    apply_scale(ui.ctx(), scale);
                } else {
                    commands.extend(state.act(UserAction::ChooseUiScale(scale)));
                }
            }
        }
    });
    commands
}

fn show_theme(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    ui.heading(TypeStyle::HEADING_2.text(catalogue.text("settings.theme")));
    for (theme, key) in [
        (Theme::System, "settings.system"),
        (Theme::Dark, "settings.dark"),
        (Theme::Light, "settings.light"),
        (Theme::HighContrast, "settings.high_contrast"),
    ] {
        let choice = ui.add_enabled(
            state.ready() && !state.busy(),
            egui::RadioButton::new(state.settings().theme() == theme, catalogue.text(key)),
        );
        crate::control_focus::reveal(ui, &choice);
        if choice.clicked() {
            commands.extend(state.act(UserAction::ChooseTheme(theme)));
        }
    }
    commands
}
