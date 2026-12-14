// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Application language selection in the shared settings file.

use super::{AppSettings, AppSettingsStore, ConfigFile, TestDirectory, Theme};
use serde_json::{Value, json};
use std::fs;
use tallyline_workflows::api::SettingsApplication;
use tallyline_workflows::api::model::{UiLanguage, UiScale};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_l10n_1_r_nf_5__language_commands_round_trip_independently_of_game_settings() {
    let directory = TestDirectory::new().expect("settings directory");
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store
        .change_game_channel("synthetic-channel")
        .expect("game channel");
    let mut loaded = store.load().expect("initial preferences");
    assert_eq!(loaded.settings.ui_language(), UiLanguage::System);
    assert!(loaded.errors.is_empty());
    for (language, tag) in [
        (UiLanguage::German, "de-DE"),
        (UiLanguage::English, "en-GB"),
        (UiLanguage::System, "system"),
    ] {
        let mut application = SettingsApplication::new(loaded.settings, store);
        application
            .change_ui_language(language)
            .expect("language save");
        let document: Value =
            serde_json::from_slice(&fs::read(&path).expect("settings file")).expect("valid JSON");
        assert_eq!(document["schema_version"], 7);
        assert_eq!(document["app"]["ui_language"], tag);
        assert_eq!(document["game"]["channel_directory"], "synthetic-channel");
        store = ConfigFile::new(path.clone());
        loaded = store.load().expect("reopened preferences");
        assert!(loaded.errors.is_empty());
        assert_eq!(loaded.settings, *application.settings());
        assert_eq!(loaded.settings.ui_language(), language);
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_l10n_1_r_nf_5__missing_or_unsupported_language_only_resets_language() {
    let directory = TestDirectory::new().expect("settings directory");
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    let expected =
        AppSettings::from_persisted(Theme::Dark, true).with_ui_scale(UiScale::Percent175);
    store.save(&expected).expect("initial preferences");
    let mut document: Value =
        serde_json::from_slice(&fs::read(&path).expect("settings file")).expect("valid JSON");
    for (value, rejected) in [
        (Some(json!("fr-FR")), "invalid language"),
        (Some(json!("de")), "invalid language"),
        (Some(json!("en-GB ")), "invalid language"),
        (Some(json!("untrusted\nvalue")), "invalid language"),
        (Some(json!(80)), "invalid language"),
        (Some(Value::Null), "invalid language"),
        (None, "missing"),
    ] {
        if let Some(value) = value {
            document["app"]["ui_language"] = value;
        } else {
            document["app"]
                .as_object_mut()
                .expect("app settings")
                .remove("ui_language");
        }
        let bytes = serde_json::to_vec(&document).expect("valid test settings");
        fs::write(&path, &bytes).expect("invalid language fixture");
        let loaded = store.load().expect("recoverable language error");
        assert_eq!(loaded.settings, expected);
        assert_eq!(loaded.errors.len(), 1);
        let issue = loaded.errors.first().expect("language error");
        assert_eq!(issue.key, "settings.language");
        assert_eq!(issue.rejected, rejected);
        assert_eq!(issue.default, "system");
        assert_eq!(fs::read(&path).expect("untouched input"), bytes);
    }
}
