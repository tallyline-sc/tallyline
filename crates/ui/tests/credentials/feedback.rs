// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public drawn credential presentation contracts.

use super::{support, symbol_paint};
use egui_kittest::kittest::Queryable;
use tallyline_egui::symbols;
use tallyline_submission::api::model::{
    AccountState, CredentialFailure, Persistence, StorageFailure,
};
use tallyline_ui::api::model::BackgroundEvent;
#[test]
fn typed_account_states_have_distinct_symbols_and_semantic_text_in_every_theme() {
    for theme in [
        tallyline_egui::Theme::Light,
        tallyline_egui::Theme::Dark,
        tallyline_egui::Theme::HighContrast,
    ] {
        let mut harness = support::form(theme, 1.0).unwrap();
        harness.set_size(egui::vec2(1000.0, 1800.0));
        for (account, label, symbol) in [
            (
                AccountState::Unconfigured,
                "No validated UEX secret key",
                symbols::KEY_OFF,
            ),
            (
                AccountState::Rejected(CredentialFailure::InvalidKey),
                "UEX refused the secret key. Check the key in your UEX profile.",
                symbols::LOCK_X,
            ),
            (
                AccountState::Rejected(CredentialFailure::NotAllowed),
                "This UEX account cannot submit DataRunner reports. Check your account status with UEX.",
                symbols::BAN,
            ),
        ] {
            harness
                .state_mut()
                .receive(BackgroundEvent::CredentialsUpdated {
                    account,
                    failure: None,
                    available_token: false,
                    fallback_available: false,
                });
            harness.run();
            harness.get_by_label(label);
            harness.get_by_label("Show key").focus();
            harness.run();
            let foreground = theme.palette().color("critical-fg").unwrap();
            let (_, colour) = symbol_paint::find(harness.output(), symbol).expect("account icon");
            assert_eq!(colour, foreground, "{theme:?} {label}");
        }
    }
}

#[test]
fn operational_failures_keep_the_accepted_account_and_distinct_actionable_feedback() {
    for theme in [
        tallyline_egui::Theme::Light,
        tallyline_egui::Theme::Dark,
        tallyline_egui::Theme::HighContrast,
    ] {
        let mut harness = support::form(theme, 1.0).unwrap();
        harness.set_size(egui::vec2(1000.0, 1800.0));
        for (failure, label, symbol, token) in [
            (
                CredentialFailure::InvalidToken,
                "UEX refused the app token. Install a current Tallyline release or enter your own token using the expert option.",
                symbols::LOCK_OFF,
                "critical-fg",
            ),
            (
                CredentialFailure::Unavailable,
                "UEX could not be reached. Check your connection and try again. Your accepted account is unchanged.",
                symbols::CLOUD_OFF,
                "caution-fg",
            ),
            (
                CredentialFailure::Storage(StorageFailure::Locked),
                "The credential store is locked or access was declined. Unlock it yourself or choose session-only.",
                symbols::LOCK_COG,
                "caution-fg",
            ),
        ] {
            let account = AccountState::Validated {
                username: "dummy-account".to_owned(),
                validated_at: tallyline_shared_kernel::api::model::Timestamp::from_seconds(100),
                persistence: Persistence::Session,
            };
            harness
                .state_mut()
                .receive(BackgroundEvent::CredentialsUpdated {
                    account,
                    failure: Some(failure),
                    available_token: false,
                    fallback_available: false,
                });
            harness.run();
            harness.get_by_label("Show key").focus();
            harness.run();
            assert!(
                matches!(harness.state().credentials().account(), AccountState::Validated { username, persistence: Persistence::Session, .. } if username == "dummy-account")
            );
            harness.get_by_label(label);
            harness.get_by_label("Validated account: dummy-account");
            let foreground = theme.palette().color(token).unwrap();
            let (_, colour) = symbol_paint::find(harness.output(), symbol).expect("failure icon");
            assert_eq!(colour, foreground, "{theme:?} {label}");
            let (_, validated) = symbol_paint::find(harness.output(), symbols::LOCK_CHECK)
                .expect("validated account");
            assert_eq!(validated, theme.palette().color("success-fg").unwrap());
            assert!(harness.output().shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(paint) if paint.galley.job.text == label && paint.galley.job.sections.iter().all(|section| section.format.color == foreground))), "{theme:?}: {label}");
            assert!(!support::exposed(&harness, "banned"));
        }
    }
}
