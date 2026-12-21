// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Existing page contents and command gathering.

use crate::api::model::{SettingsCommand, View};
use crate::api::{Catalogue, FanKitUnit, ShellState};
use crate::catalogue::Message;

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    unit: &FanKitUnit,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    state.folder_list.enter(state.view());
    egui::ScrollArea::vertical()
        .animated(false)
        .id_salt("shell-page-scroll")
        .show(ui, |ui| match state.view() {
            View::Onboarding => {
                if let Some(action) = crate::api::show_onboarding_view(ui, state, catalogue, unit) {
                    commands.extend(state.act(action));
                }
                let theme =
                    crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
                crate::credentials::show(
                    ui,
                    Message::OnboardingAccount,
                    state.credentials_mut(),
                    catalogue,
                    theme,
                );
                let test = egui::CollapsingHeader::new(catalogue.label(Message::OnboardingTest))
                    .id_salt(Message::OnboardingTest)
                    .show(ui, |ui| {
                        ui.label(catalogue.label(Message::ReleaseOnboardingTest));
                        let prepare = ui.add_enabled(
                            state.ready(),
                            egui::Button::new(tallyline_egui::button_text(
                                catalogue.label(Message::ReleasePrepareTest),
                            ))
                            .wrap(),
                        );
                        crate::control_focus::reveal(ui, &prepare);
                        if prepare.clicked() {
                            state.show_manual();
                        }
                    });
                crate::control_focus::reveal(ui, &test.header_response);
                ui.add_space(12.0);
                crate::settings_page::folder_topics(ui, state, catalogue, theme);
            }
            View::Queue => {
                state.show_submission_feedback(ui, catalogue);
                let theme =
                    crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
                state.show_panel_space(ui, catalogue, theme);
                import_status::history(ui, catalogue, theme, &state.import_history);
                if let Some(summary) = &state.last_import {
                    summary.show(ui, catalogue, theme);
                }
                crate::folder_preview::retry_panel::show(ui, state, catalogue, theme);
                state.ocr_save.status(ui, catalogue);
                state.show_captures(ui, catalogue, theme);
                state.tone.show(ui, catalogue, theme);
                let command = ui
                    .add_enabled_ui(!state.submission_busy(), |ui| {
                        crate::api::show_submission_queue(
                            ui,
                            &mut state.submission.queue,
                            catalogue,
                            theme,
                        )
                    })
                    .inner;
                if let Some(command) = command {
                    state.queue_cancel_intent(command);
                }
            }
            View::Manual => crate::manual_views::show_manual_editor(ui, state, catalogue),
            View::Reference => crate::reference_views::show_browser_contents(ui, state, catalogue),
            View::Home => workspace::show(ui, state, catalogue),
            View::Diagnostics => crate::diagnostics::show(ui, state, catalogue),
            View::Settings => {
                let theme =
                    crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
                commands.extend(crate::settings_page::show(ui, state, catalogue, theme));
            }
        });
    commands
}

mod captures;
pub(crate) mod import_status;
pub(crate) use captures::{CapturePanel, saved_source, saved_version};

mod tone;
mod workspace;

pub(crate) use tone::TonePanel;
