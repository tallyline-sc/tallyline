// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Display settings and navigation for synthetic widget examples.

use crate::api::Catalogue;
use crate::api::model::QueueCommand;
use crate::catalogue::Message;
use tallyline_egui::Density;
use tallyline_workflows::api::model::{Theme, UiLanguage, UiScale};

/// Synthetic desktop example selected for inspection.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GalleryScene {
    /// A price with a current reference and a required decision.
    #[default]
    Major,
    /// An older reference and an omitted optional field.
    Stale,
    /// Waiting, interrupted and returned jobs.
    Recovery,
    /// Finalised evidence with an explicit row choice.
    Partial,
    /// A verified editable row ready for withdrawal.
    Withdrawal,
    /// Two supplied pages with separate coverage and catalogue findings.
    Group,
}

impl GalleryScene {
    /// Whether this example accepts local edits.
    #[must_use]
    pub const fn editable(self) -> bool {
        matches!(self, Self::Major | Self::Stale)
    }
}

/// Display preferences held only for the open gallery.
pub struct GalleryOptions {
    /// Example that owns the interactive controls.
    pub scene: GalleryScene,
    /// Current interface language.
    pub language: UiLanguage,
    /// Active desktop palette.
    pub theme: Theme,
    /// Vertical spacing between controls.
    pub density: Density,
    /// Text and control scale.
    pub scale: UiScale,
    /// Retain the next edit until saving resumes.
    pub hold_edits: bool,
}

impl Default for GalleryOptions {
    fn default() -> Self {
        Self {
            scene: GalleryScene::Major,
            language: UiLanguage::English,
            theme: Theme::Dark,
            density: Density::Comfortable,
            scale: UiScale::default(),
            hold_edits: false,
        }
    }
}

/// Draws offline example controls and returns the reset button response.
pub fn show_gallery_controls(
    ui: &mut egui::Ui,
    options: &mut GalleryOptions,
    catalogue: &Catalogue,
) -> egui::Response {
    ui.heading(catalogue.label(Message::GalleryTitle));
    ui.label(catalogue.label(Message::GalleryOffline));
    display(ui, options, catalogue);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for (scene, label) in [
            (GalleryScene::Major, Message::GalleryMajor),
            (GalleryScene::Stale, Message::GalleryStale),
            (GalleryScene::Recovery, Message::GalleryRecovery),
            (GalleryScene::Partial, Message::GalleryPartial),
            (GalleryScene::Withdrawal, Message::GalleryWithdrawal),
            (GalleryScene::Group, Message::GalleryGroup),
        ] {
            let choice = ui.radio_value(&mut options.scene, scene, catalogue.label(label));
            crate::control_focus::reveal(ui, &choice);
        }
    });
    if options.scene.editable() {
        let hold = ui.checkbox(
            &mut options.hold_edits,
            catalogue.label(Message::GalleryHold),
        );
        crate::control_focus::reveal(ui, &hold);
    }
    let reset = ui.button(catalogue.label(Message::GalleryReset));
    crate::control_focus::reveal(ui, &reset);
    reset
}

/// Describes a queue action without displaying any account or receipt details.
pub fn show_gallery_preview(ui: &mut egui::Ui, command: &QueueCommand, catalogue: &Catalogue) {
    let message = match command {
        QueueCommand::Withdraw { .. } => Message::GalleryPreviewWithdraw,
        QueueCommand::AcknowledgeWithdrawal { .. } => Message::GalleryPreviewResume,
        QueueCommand::RefreshLifecycle { .. } => Message::GalleryPreviewRefresh,
        QueueCommand::Split { .. } => Message::GalleryPreviewSplit,
        QueueCommand::Resolve { .. } => Message::GalleryPreviewResolve,
        QueueCommand::Retry { .. } => Message::GalleryPreviewRetry,
        QueueCommand::Cancel { .. } => Message::GalleryPreviewCancel,
    };
    announce(ui, catalogue.label(message));
}

/// Displays the recovery instruction for an unavailable example.
pub fn show_gallery_failure(ui: &mut egui::Ui, catalogue: &Catalogue) {
    announce(ui, catalogue.label(Message::GalleryFailed));
}

fn announce(ui: &mut egui::Ui, message: &str) {
    let notice = ui.label(message);
    ui.ctx().accesskit_node_builder(notice.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

fn display(ui: &mut egui::Ui, options: &mut GalleryOptions, catalogue: &Catalogue) {
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.label(Message::SettingsLanguage));
        for (language, label) in [
            (UiLanguage::English, Message::SettingsLanguageEnglish),
            (UiLanguage::German, Message::SettingsLanguageGerman),
        ] {
            let choice = ui.radio_value(&mut options.language, language, catalogue.label(label));
            crate::control_focus::reveal(ui, &choice);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.label(Message::SettingsTheme));
        for (theme, label) in [
            (Theme::Dark, Message::SettingsDark),
            (Theme::Light, Message::SettingsLight),
            (Theme::HighContrast, Message::SettingsHighContrast),
        ] {
            let choice = ui.radio_value(&mut options.theme, theme, catalogue.label(label));
            crate::control_focus::reveal(ui, &choice);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.label(Message::GalleryDensity));
        for (density, label) in [
            (Density::Compact, Message::GalleryCompact),
            (Density::Comfortable, Message::GalleryComfortable),
        ] {
            let choice = ui.radio_value(&mut options.density, density, catalogue.label(label));
            crate::control_focus::reveal(ui, &choice);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(catalogue.label(Message::SettingsUiScalePercent));
        for scale in UiScale::ALL {
            let choice = ui.radio_value(&mut options.scale, scale, format!("{}%", scale.percent()));
            crate::control_focus::reveal(ui, &choice);
        }
    });
}
