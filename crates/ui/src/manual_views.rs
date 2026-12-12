// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual Report entry and keyboard commands.

use crate::api::{Catalogue, ShellState};
use crate::manual_editor::ManualCommand;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{Endpoint, ReferenceSnapshot};
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::ReportKey;
use tallyline_shared_kernel::api::model::TradeSide;

/// Draws persistent manual Draft entry without requiring account credentials.
pub fn show_manual_editor(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.add_enabled_ui(!state.submission_busy(), |ui| {
        show_contents(ui, state, catalogue)
    });
    crate::api::show_submission_controls(ui, state, catalogue);
}
fn show_contents(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(catalogue.text("manual.title"));
    ui.label(catalogue.text(if state.manual().selected().is_some() {
        "manual.edit_help"
    } else {
        "manual.instructions"
    }));
    if let Some(review) = state.manual().review() {
        let summary = review.summary();
        ui.label(format!(
            "{} {} {} · {} {} · {} {} · {} {}",
            catalogue.text("review.summary_prefix"),
            summary.major,
            catalogue.text("review.major_count"),
            summary.minor,
            catalogue.text("review.minor_count"),
            summary.needs_confirmation,
            catalogue.text("review.required_count"),
            summary.unreviewed,
            catalogue.text("review.unreviewed_count")
        ));
    }
    if let Some(notice) = &state.manual().notice {
        ui.label(notice);
    }
    if state.manual().busy {
        ui.label(catalogue.text("manual.working"));
    }
    drafts(ui, state, catalogue);
    let editor = ui.make_persistent_id(("manual-editor", state.manual().selected.map(|id| id.0)));
    ui.scope_builder(egui::UiBuilder::new().scope_id(editor), |ui| {
        if state.manual().busy || !state.manual().ready {
            ui.disable();
        }
        let mut actions = Vec::new();
        let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
        ui.add(tallyline_egui::Panel {
            theme,
            content: &mut |ui| {
                ui.set_width(ui.available_width());
                ui.heading(
                    tallyline_egui::TypeStyle::HEADING_3.text(catalogue.text("manual.context")),
                );
                context(ui, state, catalogue, &mut actions);
            },
        });
        let snapshot = state
            .manual()
            .environment
            .and_then(|channel| references(state, channel))
            .cloned();
        if let Some(snapshot) = snapshot {
            terminals(ui, state, catalogue, &snapshot, &mut actions);
            if state.manual().selected().is_some() {
                crate::manual_rows::show(ui, state, catalogue, &snapshot, actions, theme);
            } else {
                create(ui, state, catalogue, &snapshot);
            }
        } else if state.manual().environment.is_none() {
            ui.label(catalogue.text("manual.choose_environment"));
        } else if state.manual().selected().is_none() {
            ui.label(catalogue.text("reference.no_data"));
        }
    });
    state.show_review(ui, catalogue);
    let account = state.credentials().account().clone();
    crate::attachment_views::show_manual_attachment_editor(ui, state, catalogue, &account);
}
pub(crate) fn context_label(key: ReportKey, catalogue: &Catalogue) -> String {
    let channel = crate::reference_views::channel_name(key.environment(), catalogue);
    let side = catalogue.text(match key.side() {
        TradeSide::Buy => "manual.buy",
        TradeSide::Sell => "manual.sell",
    });
    format!(
        "{channel} · {side} · {} {}",
        catalogue.text("reference.id"),
        key.terminal().0
    )
}

fn drafts(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    if state.manual().reports.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(tallyline_egui::button_text(catalogue.text("manual.new")))
            .clicked()
        {
            state.manual_mut().new_draft();
        }
        let mut selected = None;
        for report in &state.manual().reports {
            let label = format!(
                "{} {} · {}",
                catalogue.text("manual.resume"),
                report.id().0,
                context_label(report.key(), catalogue)
            );
            let response = ui.add(egui::Button::new(tallyline_egui::button_text(label)).wrap());
            crate::control_focus::reveal(ui, &response);
            if response.clicked() {
                selected = Some(report.id());
            }
        }
        if let Some(id) = selected {
            state.manual_mut().select(id);
        }
    });
}

fn references(state: &ShellState, channel: GameEnvironment) -> Option<&ReferenceSnapshot> {
    let mapping = &state.game_witness().settings.environment_mapping;
    state.references().snapshot(mapping.environment(channel))
}

fn context_choice<T: PartialEq>(
    ui: &mut egui::Ui,
    enabled: bool,
    selection: &mut Option<T>,
    choice: T,
    label: &str,
) {
    let selected = selection.as_ref() == Some(&choice);
    let mut response = ui.add_enabled(enabled, egui::RadioButton::new(selected, label));
    crate::control_focus::reveal(ui, &response);
    if response.clicked() && !selected {
        *selection = Some(choice);
        response.mark_changed();
    }
}

fn context(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    actions: &mut Vec<ManualEdit>,
) {
    let old = state.manual().selected().map(|report| report.key());
    let can_choose = |channel| {
        old.is_none()
            || references(state, channel)
                .and_then(|snapshot| snapshot.fetched_at(Endpoint::Terminals))
                .is_some()
    };
    let mut environment = state.manual().environment;
    let mut side = state.manual().side;
    let mut missing = false;
    ui.label(catalogue.text("manual.environment"));
    ui.horizontal_wrapped(|ui| {
        for channel in crate::reference_views::CHANNELS {
            let enabled = can_choose(channel);
            missing |= !enabled;
            let label = crate::reference_views::channel_name(channel, catalogue);
            context_choice(ui, enabled, &mut environment, channel, label);
        }
    });
    let side_enabled = old.is_none() || environment.is_some_and(can_choose);
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.text("manual.side"));
        for (choice, key) in [
            (TradeSide::Buy, "manual.buy"),
            (TradeSide::Sell, "manual.sell"),
        ] {
            context_choice(ui, side_enabled, &mut side, choice, catalogue.text(key));
        }
    });
    if missing {
        ui.label(catalogue.text("manual.context_requires_references"));
    }
    if environment == state.manual().environment && side == state.manual().side {
        return;
    }
    if let Some(old) = old {
        let Some(key) = side
            .zip(environment)
            .and_then(|(side, environment)| ReportKey::new(old.terminal(), side, environment).ok())
        else {
            return;
        };
        actions.push(ManualEdit::ChangeKey(key));
    }
    state.manual_mut().environment = environment;
    state.manual_mut().side = side;
}
fn terminals(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    actions: &mut Vec<ManualEdit>,
) {
    ui.label(catalogue.text("manual.terminal"));
    let manual = state.manual_mut();
    for (query, key) in [
        (&mut manual.terminal_query, "reference.terminal_search"),
        (&mut manual.location_query, "manual.location_filter"),
    ] {
        let label = ui.label(catalogue.text(key));
        let response = ui
            .add(egui::TextEdit::singleline(query).id_salt(key))
            .labelled_by(label.id);
        if response.gained_focus() {
            ui.scroll_to_rect_animation(
                label.rect.union(response.rect),
                None,
                egui::style::ScrollAnimation::none(),
            );
        }
    }
    let recents: Vec<_> = state
        .manual()
        .reports
        .iter()
        .map(|report| report.key().terminal())
        .collect();
    let mut terminals = snapshot.terminals(&state.manual().terminal_query);
    let location = state.manual().location_query.to_lowercase();
    terminals.retain(|terminal| terminal.text().location.to_lowercase().contains(&location));
    if terminals.is_empty() {
        ui.label(catalogue.text(
            if location.is_empty() && state.manual().terminal_query.is_empty() {
                "reference.no_terminals"
            } else {
                "manual.no_matches"
            },
        ));
    }
    terminals.sort_by_key(|terminal| {
        recents
            .iter()
            .position(|id| *id == terminal.id())
            .unwrap_or(usize::MAX)
    });
    egui::ScrollArea::vertical()
        .id_salt("manual-terminal-results")
        .max_height(180.0)
        .show(ui, |ui| {
            for terminal in terminals {
                let label = format!(
                    "{} · {} · {} {}",
                    terminal.text().name,
                    terminal.text().location,
                    catalogue.text("reference.id"),
                    terminal.id().0
                );
                let response =
                    ui.selectable_label(state.manual().terminal == Some(terminal.id()), label);
                crate::control_focus::reveal(ui, &response);
                if response.clicked() {
                    state.manual_mut().terminal = Some(terminal.id());
                    state.references_mut().open_terminal(terminal.id());
                    if let Some(report) = state.manual().selected()
                        && let Ok(key) = ReportKey::new(
                            terminal.id(),
                            state.manual().side.unwrap_or(report.key().side()),
                            state
                                .manual()
                                .environment
                                .unwrap_or(report.key().environment()),
                        )
                    {
                        actions.push(ManualEdit::ChangeKey(key));
                    }
                }
            }
        });
}
fn create(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
) {
    let key = state
        .manual()
        .terminal
        .zip(state.manual().side)
        .zip(state.manual().environment)
        .and_then(|((terminal, side), environment)| {
            ReportKey::new(terminal, side, environment).ok()
        });
    if ui
        .add_enabled(
            key.is_some(),
            egui::Button::new(tallyline_egui::button_text(catalogue.text("manual.create"))),
        )
        .clicked()
        && let Some(key) = key
    {
        state.manual_mut().queue(ManualCommand::Create {
            key,
            snapshot: snapshot.clone(),
        });
    }
}
