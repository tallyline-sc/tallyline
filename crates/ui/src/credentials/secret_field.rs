// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessible secret input with transient explicit visibility.

use crate::catalogue::Message;
#[derive(Default, PartialEq, Eq)]
pub(super) enum Visibility {
    #[default]
    Masked,
    Revealed,
}

pub(super) enum SecretKind {
    Key,
    Token,
}

pub(super) fn show(
    ui: &mut egui::Ui,
    value: &mut String,
    visibility: &mut Visibility,
    catalogue: &crate::api::Catalogue,
    kind: SecretKind,
) {
    let (label_key, show_key, hide_key, salt) = match kind {
        SecretKind::Token => (
            Message::CredentialsToken,
            Message::CredentialsShowToken,
            Message::CredentialsHideToken,
            "credential-token",
        ),
        SecretKind::Key => (
            Message::CredentialsKey,
            Message::CredentialsShowKey,
            Message::CredentialsHideKey,
            "credential-key",
        ),
    };
    let label = ui.label(catalogue.label(label_key));
    let response = ui
        .add(
            egui::TextEdit::singleline(value)
                .id_salt(salt)
                .desired_width(ui.available_width())
                .password(*visibility == Visibility::Masked)
                .char_limit(1024),
        )
        .labelled_by(label.id);
    crate::control_focus::reveal(ui, &response);
    if value.is_empty() {
        *visibility = Visibility::Masked;
    }
    if matches!(kind, SecretKind::Key) {
        ui.label(
            tallyline_egui::TypeStyle::BODY.text(catalogue.label(Message::CredentialsKeyHint)),
        );
    }
    let response = ui.button(tallyline_egui::button_text(catalogue.label(
        if *visibility == Visibility::Revealed {
            hide_key
        } else {
            show_key
        },
    )));
    crate::control_focus::reveal(ui, &response);
    if response.clicked() {
        *visibility = if *visibility == Visibility::Masked {
            Visibility::Revealed
        } else {
            Visibility::Masked
        };
    }
}
