// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual Report entry and keyboard commands.

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::manual_editor::ManualCommand;
use tallyline_reference_data::api::model::{Endpoint, ReferenceSnapshot};
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::{Report, ReportKey};
use tallyline_shared_kernel::api::model::TradeSide;

/// Draws persistent manual Draft entry without requiring account credentials.
pub fn show_manual_editor(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.add_enabled_ui(!state.submission_busy(), |ui| {
        show_contents(ui, state, catalogue, EditorScope::Full)
    });
    crate::api::show_submission_controls(ui, state, catalogue);
}

/// Draws the selected Draft’s values and confirmation dialogue with fixed context.
pub fn show_manual_values(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    if state.manual().selected().is_some() {
        ui.add_enabled_ui(!state.submission_busy(), |ui| {
            show_contents(ui, state, catalogue, EditorScope::Values)
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorScope {
    Full,
    Values,
}

fn show_contents(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    scope: EditorScope,
) {
    ui.heading(catalogue.label(Message::ManualTitle));
    ui.label(catalogue.label(if state.manual().selected().is_some() {
        Message::ManualEditHelp
    } else {
        Message::ManualInstructions
    }));
    if let Some(review) = state.manual().review() {
        let summary = review.summary();
        ui.label(format!(
            "{} {} {} · {} {} · {} {} · {} {}",
            catalogue.label(Message::ReviewSummaryPrefix),
            summary.major,
            catalogue.label(Message::ReviewMajorCount),
            summary.minor,
            catalogue.label(Message::ReviewMinorCount),
            summary.needs_confirmation,
            catalogue.label(Message::ReviewRequiredCount),
            summary.unreviewed,
            catalogue.label(Message::ReviewUnreviewedCount)
        ));
    }
    if let Some(notice) = state.manual().notice {
        ui.label(catalogue.label(notice));
    }
    if state.manual().busy {
        ui.label(catalogue.label(Message::ManualWorking));
    }
    if scope == EditorScope::Full {
        ui.scope_builder(
            egui::UiBuilder::new().scope_id(egui::Id::unique("manual-drafts")),
            |ui| drafts(ui, state, catalogue),
        );
    } else if let Some(report) = state.manual().selected() {
        ui.label(context_label(report.key(), catalogue));
    }
    let editor = ui.make_persistent_id(("manual-editor", state.manual().selected.map(|id| id.0)));
    let editing = ui
        .scope_builder(egui::UiBuilder::new().scope_id(editor), |ui| {
            if !state.manual().ready || (state.manual().busy && !state.manual().review.updating()) {
                ui.disable();
            }
            let mut actions = Vec::new();
            let theme =
                crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
            if scope == EditorScope::Full {
                ui.add(tallyline_egui::Panel {
                    theme,
                    content: &mut |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading(
                            tallyline_egui::TypeStyle::HEADING_3
                                .text(catalogue.label(Message::ManualContext)),
                        );
                        if state.manual().busy {
                            ui.disable();
                        }
                        context(ui, state, catalogue, &mut actions);
                    },
                });
            }
            let snapshot = state
                .manual()
                .environment
                .and_then(|channel| state.channel_snapshot(channel))
                .cloned();
            if let Some(snapshot) = snapshot {
                crate::staff_notice::banner(
                    ui,
                    &snapshot,
                    crate::reference_views::environment_name(snapshot.environment(), catalogue),
                    catalogue,
                    theme,
                );
                if scope == EditorScope::Full {
                    terminals(ui, state, catalogue, &snapshot, &mut actions);
                }
                if state.manual().selected().is_some() {
                    return crate::manual_rows::show(
                        ui, state, catalogue, &snapshot, actions, theme,
                    );
                }
                create(ui, state, catalogue, &snapshot);
            } else if state.manual().environment.is_none() {
                ui.label(catalogue.label(Message::ManualChooseEnvironment));
            } else if state.manual().selected().is_none() {
                ui.label(catalogue.label(Message::ReferenceNoData));
            }
            false
        })
        .inner;
    state.show_review(ui, catalogue, editing);
    if scope == EditorScope::Full {
        let account = state.credentials().account().clone();
        crate::attachment_views::show_manual_attachment_editor(ui, state, catalogue, &account);
    }
}
pub(crate) fn context_label(key: ReportKey, catalogue: &Catalogue) -> String {
    let channel = crate::reference_views::channel_name(key.environment(), catalogue);
    let side = catalogue.label(match key.side() {
        TradeSide::Buy => Message::ManualBuy,
        TradeSide::Sell => Message::ManualSell,
    });
    format!(
        "{channel} · {side} · {} {}",
        catalogue.label(Message::ReferenceId),
        key.terminal().0
    )
}

pub(crate) fn draft_label(report: &Report, catalogue: &Catalogue, title: Message) -> String {
    catalogue.draft_label(title, report.id(), &context_label(report.key(), catalogue))
}

pub(crate) fn resume_button(
    ui: &mut egui::Ui,
    report: &Report,
    catalogue: &Catalogue,
) -> egui::Response {
    let label = draft_label(report, catalogue, Message::ManualResume);
    let response = ui
        .push_id((Message::ManualResume, report.id().0), |ui| {
            ui.add(egui::Button::new(tallyline_egui::button_text(label)).wrap())
        })
        .inner;
    crate::control_focus::retain(ui, &response);
    response
}

fn drafts(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    if state.manual().reports.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let new_draft = ui.button(tallyline_egui::button_text(
            catalogue.label(Message::ManualNew),
        ));
        crate::control_focus::reveal(ui, &new_draft);
        if new_draft.clicked() {
            state.manual_mut().new_draft();
        }
        let mut selected = None;
        for report in &state.manual().reports {
            if resume_button(ui, report, catalogue).clicked() {
                selected = Some(report.id());
            }
        }
        if let Some(id) = selected {
            state.manual_mut().select(id);
        }
    });
}

fn context_choice<T: PartialEq>(
    ui: &mut egui::Ui,
    enabled: bool,
    selection: &mut Option<T>,
    choice: T,
    label: &str,
) -> bool {
    let selected = selection.as_ref() == Some(&choice);
    let mut response = ui.add_enabled(enabled, egui::RadioButton::new(selected, label));
    crate::control_focus::reveal(ui, &response);
    if response.clicked() && !selected {
        *selection = Some(choice);
        response.mark_changed();
    }
    response.clicked()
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
            || state
                .channel_snapshot(channel)
                .and_then(|snapshot| snapshot.fetched_at(Endpoint::Terminals))
                .is_some()
    };
    let mut environment = state.manual().environment;
    let mut side = state.manual().side;
    let mut missing = false;
    let mut channel_clicked = false;
    ui.label(catalogue.label(Message::ManualEnvironment));
    ui.horizontal_wrapped(|ui| {
        for channel in crate::reference_views::CHANNELS {
            let enabled = can_choose(channel);
            missing |= !enabled;
            let label = crate::reference_views::channel_name(channel, catalogue);
            channel_clicked |= context_choice(ui, enabled, &mut environment, channel, label);
        }
    });
    let side_enabled = old.is_none() || environment.is_some_and(can_choose);
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.label(Message::ManualSide));
        for (choice, key) in [
            (TradeSide::Buy, Message::ManualBuy),
            (TradeSide::Sell, Message::ManualSell),
        ] {
            context_choice(ui, side_enabled, &mut side, choice, catalogue.label(key));
        }
    });
    if missing {
        ui.label(catalogue.label(Message::ManualContextRequiresReferences));
    }
    if environment == state.manual().environment && side == state.manual().side {
        if channel_clicked {
            state.manual_mut().choose_channel(environment);
        }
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
    if channel_clicked {
        state.manual_mut().choose_channel(environment);
    }
    state.manual_mut().side = side;
}
fn terminals(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    actions: &mut Vec<ManualEdit>,
) {
    ui.label(catalogue.label(Message::ManualTerminal));
    let manual = state.manual_mut();
    for (query, key) in [
        (&mut manual.terminal_query, Message::ReferenceTerminalSearch),
        (&mut manual.location_query, Message::ManualLocationFilter),
    ] {
        let label = ui.label(catalogue.label(key));
        let response = ui
            .add(egui::TextEdit::singleline(query).id_salt(key))
            .labelled_by(label.id);
        crate::control_focus::retain_labelled(ui, &response, &label);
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
        ui.label(catalogue.label(
            if location.is_empty() && state.manual().terminal_query.is_empty() {
                Message::ReferenceNoTerminals
            } else {
                Message::ManualNoMatches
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
            if state.manual().busy {
                ui.disable();
            }
            for terminal in terminals {
                let label = format!(
                    "{} · {} · {} {}",
                    terminal.text().name,
                    terminal.text().location,
                    catalogue.label(Message::ReferenceId),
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
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::ManualCreate),
            )),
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
