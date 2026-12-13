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
            }
            View::Queue => {
                if let Some(feedback) = &state.submission.feedback {
                    crate::submission_feedback::show(ui, feedback, catalogue);
                }
                let theme =
                    crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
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
            View::Home => home(ui, state, catalogue),
            View::Diagnostics => crate::diagnostics::show(ui, state, catalogue),
            View::Settings => {
                let theme =
                    crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
                commands.extend(crate::settings_page::show(ui, state, catalogue, theme));
            }
        });
    commands
}

fn home(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    use tallyline_egui::TypeStyle;
    use tallyline_reference_data::api::model::ReferenceState;

    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::HomeTitle)));
    let has_drafts = !state.manual().reports.is_empty();
    let needs_data = state
        .reference_snapshot()
        .is_none_or(|snapshot| snapshot.state() == ReferenceState::NoReferenceData);
    let (hint, action, open): (_, _, fn(&mut ShellState)) = if has_drafts {
        (
            Message::HomeResumeHint,
            Message::HomeManualAction,
            ShellState::show_manual,
        )
    } else if needs_data {
        (
            Message::HomeReferenceHint,
            Message::HomeReferenceAction,
            ShellState::show_reference,
        )
    } else {
        (
            Message::HomeManualHint,
            Message::HomeManualAction,
            ShellState::show_manual,
        )
    };
    ui.label(TypeStyle::BODY.text(catalogue.label(hint)));
    let response = ui
        .push_id(action, |ui| {
            ui.button(tallyline_egui::button_text(catalogue.label(action)))
        })
        .inner;
    crate::control_focus::reveal(ui, &response);
    if response.clicked() {
        open(state);
    }
}
