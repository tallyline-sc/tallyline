// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The complete legal placements shared by desktop rendering and pinning tests.

use crate::api::model::{LegalPlacement, UserAction};
use crate::api::{Catalogue, FanKitUnit, ShellState};
use crate::catalogue::Message;

/// A direct user request from the About content.
pub enum AboutAction {
    /// Show the full bundled GPL text.
    ShowGpl,
    /// Show the generated offline component catalogue.
    ShowLicences,
}

/// Draws the first onboarding screen and returns its direct user action.
pub fn show_onboarding_view(
    ui: &mut egui::Ui,
    state: &ShellState,
    catalogue: &Catalogue,
    unit: &FanKitUnit,
) -> Option<UserAction> {
    unit.show_placement(ui, LegalPlacement::Onboarding, catalogue);
    ui.label(catalogue.label(Message::OnboardingIntroduction));
    ui.add_enabled(
        state.ready() && !state.busy(),
        egui::Button::new(tallyline_egui::button_text(
            catalogue.label(Message::OnboardingContinue),
        )),
    )
    .clicked()
    .then_some(UserAction::ContinueOnboarding)
}

/// Draws all About content and returns direct user requests without opening a dialog.
pub fn show_about_view(
    ui: &mut egui::Ui,
    catalogue: &Catalogue,
    unit: &FanKitUnit,
) -> Vec<AboutAction> {
    show_about_view_with_build(
        ui,
        catalogue,
        unit,
        &crate::api::model::BuildPresentation::Unavailable,
    )
}

pub(crate) fn show_about_view_with_build(
    ui: &mut egui::Ui,
    catalogue: &Catalogue,
    unit: &FanKitUnit,
    build: &crate::api::model::BuildPresentation,
) -> Vec<AboutAction> {
    let mut actions = Vec::new();
    unit.show_placement(ui, LegalPlacement::About, catalogue);
    ui.label(catalogue.label(Message::AboutUnofficial));
    ui.label(catalogue.label(Message::AboutCopyright));
    match build {
        crate::api::model::BuildPresentation::Unavailable => {
            ui.label(catalogue.label(Message::AboutBuildUnavailable));
        }
        crate::api::model::BuildPresentation::Development { version, platform } => {
            ui.label(format!(
                "{} {version} · {platform}",
                catalogue.label(Message::AboutDevelopment)
            ));
        }
        crate::api::model::BuildPresentation::Release {
            version, platform, ..
        } => {
            ui.label(format!(
                "{} {version} · {platform}",
                catalogue.label(Message::AboutBuildVersion)
            ));
        }
    }
    ui.label(catalogue.label(Message::AboutWarranty));
    if ui
        .button(tallyline_egui::button_text(
            catalogue.label(Message::AboutGpl),
        ))
        .clicked()
    {
        actions.push(AboutAction::ShowGpl);
    }
    if ui
        .button(tallyline_egui::button_text(
            catalogue.label(Message::AboutLicences),
        ))
        .clicked()
    {
        actions.push(AboutAction::ShowLicences);
    }
    let (source, release) = match build {
        crate::api::model::BuildPresentation::Release { tag, commit, .. } => (
            format!("https://github.com/tallyline-sc/tallyline/tree/{commit}"),
            format!("https://github.com/tallyline-sc/tallyline/releases/tag/{tag}"),
        ),
        crate::api::model::BuildPresentation::Development { .. }
        | crate::api::model::BuildPresentation::Unavailable => (
            "https://github.com/tallyline-sc/tallyline".to_owned(),
            "https://github.com/tallyline-sc/tallyline/releases".to_owned(),
        ),
    };
    ui.hyperlink_to(catalogue.label(Message::AboutSource), source);
    ui.hyperlink_to(catalogue.label(Message::AboutRelease), release);
    actions
}
