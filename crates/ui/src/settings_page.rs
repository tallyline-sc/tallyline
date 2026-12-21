// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single-column topic panels for existing desktop preferences.

use crate::api::model::{SettingsCommand, UserAction};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::model::{PanelReserve, Theme, UiLanguage, UiScale};

type Section = fn(&mut egui::Ui, &mut ShellState, &Catalogue) -> Vec<SettingsCommand>;

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::SettingsTitle)));
    let sections: [(Message, Section); 10] = [
        (Message::SettingsLanguage, show_language),
        (Message::SettingsTheme, self::show_theme),
        (Message::SettingsUiScalePercent, show_scale),
        (Message::SettingsPanelReserve, show_reserve),
        (
            Message::SettingsVersionTitle,
            crate::version_stamp_settings::show,
        ),
        (Message::SettingsStockTitle, crate::stock_settings::show),
        (
            Message::SettingsSubmission,
            crate::api::show_submission_settings,
        ),
        (Message::UpdateTitle, crate::updates::settings),
        (
            Message::ReferenceMapping,
            crate::reference_views::show_mapping,
        ),
        (Message::WitnessTitle, crate::game_witness::show),
    ];
    for (key, show) in sections {
        topic(ui, catalogue, theme, key, |ui| {
            commands.extend(show(ui, state, catalogue));
        });
        ui.add_space(12.0);
    }
    self::folder_topics(ui, state, catalogue, theme);
    ui.add_space(12.0);
    let done = ui.button(tallyline_egui::button_text(
        catalogue.label(Message::ActionDone),
    ));
    crate::control_focus::reveal(ui, &done);
    if done.clicked() {
        state.leave_settings();
    }
    crate::credentials::show(
        ui,
        Message::CredentialsTitle,
        state.credentials_mut(),
        catalogue,
        theme,
    );
    commands
}

pub(crate) fn apply_scale(context: &egui::Context, scale: UiScale) {
    context.set_zoom_factor(f32::from(scale.percent()) / 100.0);
}

fn show_language(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsLanguage)));
    ui.label(catalogue.label(Message::SettingsLanguageHint));
    let mut commands = Vec::new();
    for language in UiLanguage::ALL {
        let key = match language {
            UiLanguage::System => Message::SettingsLanguageSystem,
            UiLanguage::English => Message::SettingsLanguageEnglish,
            UiLanguage::German => Message::SettingsLanguageGerman,
        };
        let active = state.settings().ui_language() == language;
        let choice = ui.add_enabled(
            state.ready() && !state.busy(),
            egui::RadioButton::new(active, catalogue.label(key)),
        );
        if state.language_focus == Some(language) && !state.busy() {
            state.language_focus = None;
            if ui.memory(|memory| memory.focused().is_none()) {
                choice.request_focus();
            }
        }
        crate::control_focus::reveal(ui, &choice);
        if choice.clicked() && !active {
            state.language_focus = choice.has_focus().then_some(language);
            commands.extend(state.act(UserAction::ChooseLanguage(language)));
        }
    }
    commands
}

fn show_scale(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsUiScalePercent)));
    ui.label(catalogue.label(Message::SettingsScaleHint));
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

fn show_reserve(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsPanelReserve)));
    ui.label(catalogue.label(Message::SettingsReserveHint));
    let saved = state.settings().panel_reserve();
    let mut commands = Vec::new();
    ui.horizontal_wrapped(|ui| {
        for reserve in PanelReserve::ALL {
            let choice = ui.add_enabled(
                state.ready() && !state.busy() && !state.ocr_save.pending(),
                egui::RadioButton::new(saved == reserve, format!("{}\u{a0}MiB", reserve.mib())),
            );
            crate::control_focus::reveal(ui, &choice);
            if choice.clicked() && reserve != saved {
                commands.extend(state.act(UserAction::ChoosePanelReserve(reserve)));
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
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsTheme)));
    for (theme, key) in [
        (Theme::System, Message::SettingsSystem),
        (Theme::Dark, Message::SettingsDark),
        (Theme::Light, Message::SettingsLight),
        (Theme::HighContrast, Message::SettingsHighContrast),
    ] {
        let choice = ui.add_enabled(
            state.ready() && !state.busy(),
            egui::RadioButton::new(state.settings().theme() == theme, catalogue.label(key)),
        );
        crate::control_focus::reveal(ui, &choice);
        if choice.clicked() {
            commands.extend(state.act(UserAction::ChooseTheme(theme)));
        }
    }
    commands
}

pub(crate) fn folder_topics(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) {
    self::topic(ui, catalogue, theme, Message::SettingsFolderTitle, |ui| {
        crate::folder_preview::panel::show(ui, state, catalogue);
    });
    ui.add_space(12.0);
    self::topic(ui, catalogue, theme, Message::SettingsFolderList, |ui| {
        crate::folder_preview::management::show(ui, state, catalogue, theme);
    });
}

pub(crate) fn topic(
    ui: &mut egui::Ui,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
    key: Message,
    mut content: impl FnMut(&mut egui::Ui),
) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(key)
            .accessibility_role(egui::accesskit::Role::Group)
            .accessibility_label(catalogue.label(key)),
        |ui| {
            ui.add(tallyline_egui::Panel {
                theme,
                content: &mut |ui| {
                    ui.set_width(ui.available_width());
                    content(ui);
                },
            });
        },
    );
}
