// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cached reference browsing and environment status presentation.

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_egui::TypeStyle;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{Endpoint, ReferenceState, UexEnvironment};

pub(crate) const CHANNELS: [GameEnvironment; 5] = [
    GameEnvironment::Live,
    GameEnvironment::Hotfix,
    GameEnvironment::Ptu,
    GameEnvironment::Eptu,
    GameEnvironment::TechPreview,
];

pub(crate) fn channel_name(channel: GameEnvironment, catalogue: &Catalogue) -> &str {
    catalogue.label(match channel {
        GameEnvironment::Live => Message::ReferenceLive,
        GameEnvironment::Hotfix => Message::ReferenceHotfix,
        GameEnvironment::Ptu => Message::ReferencePtu,
        GameEnvironment::Eptu => Message::ReferenceEptu,
        GameEnvironment::TechPreview => Message::ReferenceTechPreview,
    })
}

/// Draws cached vocabularies and queues only explicit reference requests.
pub fn show_reference_browser(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    show_reference_status(ui, state, catalogue);
    show_browser_contents(ui, state, catalogue);
}

pub(crate) fn show_browser_contents(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) {
    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::ReferenceTitle)));
    ui.label(TypeStyle::BODY.text(catalogue.label(Message::ReferenceChannel)));
    ui.horizontal_wrapped(|ui| {
        for channel in CHANNELS {
            if ui
                .selectable_label(
                    state.references().channel() == channel,
                    channel_name(channel, catalogue),
                )
                .clicked()
            {
                state.references_mut().choose_channel(channel);
            }
        }
    });
    if ui
        .add_enabled(
            !state.references().refreshing(),
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::ReferenceRefresh),
            )),
        )
        .clicked()
    {
        state.references_mut().refresh();
    }
    if let Some(snapshot) = state.reference_snapshot()
        && let Some(versions) = snapshot.game_versions()
    {
        let version = match snapshot.environment() {
            UexEnvironment::Live => Some(versions.live.as_str()),
            UexEnvironment::Ptu => versions.ptu.as_deref(),
        };
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::ReferenceVersion),
            version.unwrap_or(catalogue.label(Message::ReferenceNoVersion))
        ));
    }
    ui.separator();
    terminals(ui, state, catalogue);
    ui.separator();
    commodities(ui, state, catalogue);
}

pub(crate) fn show_reference_status(ui: &mut egui::Ui, state: &ShellState, catalogue: &Catalogue) {
    show_reference_summary(ui, state, catalogue);
    show_reference_details(ui, state, catalogue);
    show_reference_warnings(ui, state, catalogue);
    let mapping = &state.game_witness().settings.environment_mapping;
    let environment = mapping.environment(state.references().channel());
    ui.label(format!(
        "{} {}",
        catalogue.label(Message::ReferenceEnvironment),
        environment_name(environment, catalogue)
    ));
}

pub(crate) fn show_reference_summary(ui: &mut egui::Ui, state: &ShellState, catalogue: &Catalogue) {
    let key = match state.reference_snapshot().map(|snapshot| snapshot.state()) {
        None | Some(ReferenceState::NoReferenceData) => Message::ReferenceNoData,
        Some(ReferenceState::Cached) => Message::ReferenceCached,
        Some(ReferenceState::Offline) => Message::ReferenceOffline,
    };
    ui.label(catalogue.label(key));
    if state.references().refreshing() {
        ui.label(catalogue.label(Message::ReferenceRefreshing));
    }
}

pub(crate) fn show_reference_age(ui: &mut egui::Ui, state: &ShellState, catalogue: &Catalogue) {
    if let Some(snapshot) = state.reference_snapshot() {
        let oldest = [
            Endpoint::Terminals,
            Endpoint::Commodities,
            Endpoint::GameVersions,
            Endpoint::StatusLevels,
            Endpoint::Parameters,
        ]
        .into_iter()
        .filter_map(|endpoint| snapshot.fetched_at(endpoint))
        .min();
        if let Some(at) = oldest {
            let text = state.references().age_seconds(at).map_or_else(
                || catalogue.label(Message::ReferenceAgeUnknown).to_owned(),
                |age| {
                    format!(
                        "{} {}",
                        catalogue.label(Message::ShellReferenceAge),
                        crate::manual_age::seconds(age, catalogue)
                    )
                },
            );
            ui.label(TypeStyle::UI_SMALL.text(text));
        }
    }
}
pub(crate) fn show_reference_details(ui: &mut egui::Ui, state: &ShellState, catalogue: &Catalogue) {
    if let Some(snapshot) = state.reference_snapshot() {
        ui.horizontal_wrapped(|ui| {
            for (endpoint, key) in [
                (Endpoint::Terminals, Message::ReferenceTerminals),
                (Endpoint::Commodities, Message::ReferenceCommodities),
                (Endpoint::GameVersions, Message::ReferenceVersions),
                (Endpoint::StatusLevels, Message::ReferenceStatusLevels),
                (Endpoint::Parameters, Message::ReferenceParameters),
            ] {
                let age = snapshot.fetched_at(endpoint).map_or_else(
                    || catalogue.label(Message::ReferenceNeverLoaded).to_owned(),
                    |at| match state.references().age_seconds(at) {
                        Some(age) => format!(
                            "{} {}",
                            catalogue.label(Message::ReferenceAge),
                            crate::manual_age::seconds(age, catalogue)
                        ),
                        None => catalogue.label(Message::ReferenceAgeUnknown).to_owned(),
                    },
                );
                ui.label(format!("{}: {age}", catalogue.label(key)));
            }
        });
    }
}

pub(crate) fn show_reference_warnings(
    ui: &mut egui::Ui,
    state: &ShellState,
    catalogue: &Catalogue,
) {
    if let Some(diagnostic) = state.references().diagnostic() {
        ui.label(format!(
            "{} HTTP {}; {} {}; {} {}",
            catalogue.label(Message::ReferenceNonJson),
            diagnostic.http_status,
            catalogue.label(Message::ReferenceRay),
            diagnostic
                .cf_ray
                .as_deref()
                .unwrap_or(catalogue.label(Message::ReferenceRayUnavailable)),
            catalogue.label(Message::ReferenceObservedMs),
            diagnostic.observed_at.millis()
        ));
    }
    if let Some(notification) = state
        .reference_snapshot()
        .and_then(|snapshot| snapshot.parameters())
        .and_then(|parameters| parameters.staff_notification())
    {
        ui.label(catalogue.label(Message::ReferenceStaffNotification));
        ui.label(notification);
    }
}

pub(crate) fn environment_name(environment: UexEnvironment, catalogue: &Catalogue) -> &str {
    catalogue.label(match environment {
        UexEnvironment::Live => Message::ReferenceUexLive,
        UexEnvironment::Ptu => Message::ReferenceUexPtu,
    })
}

fn terminals(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_3.text(catalogue.label(Message::ReferenceTerminals)));
    let label = ui.label(catalogue.label(Message::ReferenceTerminalSearch));
    ui.add(
        egui::TextEdit::singleline(state.references_mut().terminal_query())
            .id_salt("reference-terminal-search"),
    )
    .labelled_by(label.id);
    let items: Vec<_> = state
        .reference_snapshot()
        .map(|snapshot| {
            snapshot
                .terminals(state.references().terminal_search())
                .into_iter()
                .map(|item| {
                    (
                        item.id(),
                        format!(
                            "{} · {} · {} {}",
                            item.text().name,
                            item.text().location,
                            catalogue.label(Message::ReferenceId),
                            item.id().0
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if items.is_empty() {
        ui.label(catalogue.label(Message::ReferenceNoTerminals));
    }
    egui::ScrollArea::vertical()
        .id_salt("reference-terminals")
        .max_height(ui.available_height() / 2.0)
        .show(ui, |ui| {
            for (id, label) in items {
                if ui
                    .selectable_label(state.references().selected_terminal() == Some(id), label)
                    .clicked()
                {
                    state.open_reference_terminal(id);
                }
            }
        });
}

fn commodities(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_3.text(catalogue.label(Message::ReferenceCommodities)));
    let label = ui.label(catalogue.label(Message::ReferenceCommoditySearch));
    ui.add(
        egui::TextEdit::singleline(state.references_mut().commodity_query())
            .id_salt("reference-commodity-search"),
    )
    .labelled_by(label.id);
    let items: Vec<_> = state
        .reference_snapshot()
        .map(|snapshot| {
            snapshot
                .commodities(state.references().commodity_search())
                .into_iter()
                .map(|item| {
                    (
                        item.id(),
                        format!(
                            "{} · {} · {} {}",
                            item.name(),
                            item.code(),
                            catalogue.label(Message::ReferenceId),
                            item.id().0
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if items.is_empty() {
        ui.label(catalogue.label(Message::ReferenceNoCommodities));
    }
    egui::ScrollArea::vertical()
        .id_salt("reference-commodities")
        .show(ui, |ui| {
            for (id, label) in items {
                if ui
                    .selectable_label(state.references().selected_commodity() == Some(id), label)
                    .clicked()
                {
                    state.select_reference_commodity(id);
                }
            }
        });
}

pub(crate) fn show_mapping(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<crate::api::model::SettingsCommand> {
    use crate::api::model::UserAction;
    let mut commands = Vec::new();
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::ReferenceMapping)));
    ui.label(catalogue.label(Message::ReferenceMappingExplanation));
    for channel in CHANNELS {
        ui.horizontal_wrapped(|ui| {
            ui.label(channel_name(channel, catalogue));
            let selected = state
                .game_witness()
                .settings
                .environment_mapping
                .environment(channel);
            for environment in [UexEnvironment::Live, UexEnvironment::Ptu] {
                let choice = ui.add_enabled(
                    state.ready() && !state.busy(),
                    egui::RadioButton::new(
                        selected == environment,
                        environment_name(environment, catalogue),
                    ),
                );
                crate::control_focus::reveal(ui, &choice);
                if choice.clicked() {
                    commands.extend(
                        state.act(UserAction::ChangeEnvironmentMapping(channel, environment)),
                    );
                }
            }
        });
    }
    commands
}
