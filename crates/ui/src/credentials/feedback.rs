// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed account and operational credential feedback.

use tallyline_egui::symbols::{self, Symbol};
use tallyline_submission::api::model::{AccountState, CredentialFailure, Persistence};

const ICON_SIZE: f32 = 20.0;

pub(super) fn show(
    ui: &mut egui::Ui,
    account: &AccountState,
    failure: Option<CredentialFailure>,
    catalogue: &crate::api::Catalogue,
    theme: tallyline_egui::Theme,
) {
    match account {
        AccountState::Unconfigured => self::line(
            ui,
            catalogue.text("credentials.unconfigured"),
            symbols::KEY_OFF,
            "critical-fg",
            theme,
        ),
        AccountState::Rejected(reason) => self::failure(ui, *reason, catalogue, theme),
        AccountState::Validated {
            username,
            persistence,
            ..
        } => {
            self::line(
                ui,
                &format!("{}: {username}", catalogue.text("credentials.validated")),
                symbols::LOCK_CHECK,
                "success-fg",
                theme,
            );
            ui.label(catalogue.text(match persistence {
                Persistence::Durable => "credentials.durable",
                Persistence::Session => "credentials.session",
            }));
        }
    }
    if let Some(failure) = failure {
        self::failure(ui, failure, catalogue, theme);
    }
}

fn failure(
    ui: &mut egui::Ui,
    failure: CredentialFailure,
    catalogue: &crate::api::Catalogue,
    theme: tallyline_egui::Theme,
) {
    let (symbol, tone) = match failure {
        CredentialFailure::InvalidKey => (symbols::LOCK_X, "critical-fg"),
        CredentialFailure::NotAllowed => (symbols::BAN, "critical-fg"),
        CredentialFailure::InvalidInput => (symbols::EDIT, "critical-fg"),
        CredentialFailure::InvalidToken | CredentialFailure::MissingToken => {
            (symbols::LOCK_OFF, "critical-fg")
        }
        CredentialFailure::UpdateRequired | CredentialFailure::ClientVersionMissing => {
            (symbols::CIRCLE_ARROW_UP, "caution-fg")
        }
        CredentialFailure::Unavailable | CredentialFailure::Superseded => {
            (symbols::CLOUD_OFF, "caution-fg")
        }
        CredentialFailure::Storage(_) => (symbols::LOCK_COG, "caution-fg"),
    };
    self::line(
        ui,
        catalogue.text(self::failure_key(failure)),
        symbol,
        tone,
        theme,
    );
}

fn line(ui: &mut egui::Ui, text: &str, symbol: Symbol, tone: &str, theme: tallyline_egui::Theme) {
    let colour = theme
        .palette()
        .color(tone)
        .unwrap_or_else(|| ui.visuals().text_color());
    ui.horizontal_top(|ui| {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ICON_SIZE, ICON_SIZE), egui::Sense::hover());
        symbol.paint(ui.painter(), rect, colour);
        ui.add(egui::Label::new(tallyline_egui::TypeStyle::BODY.text(text).color(colour)).wrap());
    });
}
fn failure_key(failure: CredentialFailure) -> &'static str {
    use tallyline_submission::api::model::StorageFailure;
    match failure {
        CredentialFailure::InvalidInput => "credentials.invalid_input",
        CredentialFailure::InvalidKey => "credentials.invalid_key",
        CredentialFailure::NotAllowed => "credentials.not_allowed",
        CredentialFailure::InvalidToken => "credentials.invalid_token",
        CredentialFailure::MissingToken => "credentials.token_missing",
        CredentialFailure::UpdateRequired | CredentialFailure::ClientVersionMissing => {
            "credentials.update"
        }
        CredentialFailure::Unavailable | CredentialFailure::Superseded => "credentials.unavailable",
        CredentialFailure::Storage(StorageFailure::Unavailable) => {
            "credentials.storage_unavailable"
        }
        CredentialFailure::Storage(StorageFailure::Locked) => "credentials.locked",
        CredentialFailure::Storage(StorageFailure::Corrupt) => "credentials.corrupt",
        CredentialFailure::Storage(StorageFailure::OutcomeUnknown) => "credentials.uncertain",
        CredentialFailure::Storage(StorageFailure::WriteFailed) => "credentials.save_failed",
    }
}
