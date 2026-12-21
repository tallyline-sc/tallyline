// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop scaling, exact configuration backups and independent fallback.

use super::{AppSettings, AppSettingsStore, ConfigFile, TestDirectory, Theme, backed_store};
use serde_json::{Value, json};
use std::fs;
use tallyline_workflows::api::model::{UiLanguage, UiScale, UpdateChecks};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_5__ui_scale_round_trips_as_whole_percentages() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("settings.json");
    for scale in UiScale::ALL {
        let settings = AppSettings::from_persisted(Theme::HighContrast, true).with_ui_scale(scale);
        ConfigFile::new(path.clone()).save(&settings).unwrap();
        let mut store = ConfigFile::new(path.clone());
        store.migrate().unwrap();
        let source = store.backup_source().unwrap().unwrap();
        assert_eq!(source.schema, 9);
        let document: Value = serde_json::from_slice(&source.bytes).unwrap();
        assert_eq!(document["app"]["ui_scale_percent"], scale.percent());
        store.change_game_channel("synthetic-channel").unwrap();
        let loaded = store.load().unwrap();
        assert!(loaded.errors.is_empty());
        assert_eq!(loaded.settings, settings);
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_5__missing_or_unsupported_ui_scale_only_resets_scale() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    let expected =
        AppSettings::from_persisted(Theme::Dark, true).with_ui_language(UiLanguage::German);
    store.save(&expected).unwrap();
    let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (value, rejected) in [
        (Some(json!(79)), "79"),
        (Some(json!(99)), "99"),
        (Some(json!(130)), "130"),
        (Some(json!(201)), "201"),
        (Some(json!(65536 + 125)), "65661"),
        (Some(json!(150.5)), "150.5"),
        (Some(json!("125")), "invalid percentage"),
        (Some(Value::Null), "invalid percentage"),
        (None, "missing"),
    ] {
        if let Some(value) = value {
            document["app"]["ui_scale_percent"] = value;
        } else {
            document["app"]
                .as_object_mut()
                .unwrap()
                .remove("ui_scale_percent");
        }
        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.settings, expected);
        assert_eq!(loaded.errors.len(), 1);
        let issue = loaded.errors.first().unwrap();
        assert_eq!(issue.key, "settings.ui_scale_percent");
        assert_eq!(issue.default, "100");
        assert_eq!(issue.rejected, rejected);
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11_r_nf_5__schema_six_requires_exact_backup_and_preserves_every_existing_preference() {
    let directory = TestDirectory::new().unwrap();
    let path = directory.0.join("settings.json");
    let previous = br#"{
        "schema_version":6,
        "app":{"theme":"light","onboarding_complete":true,"stock_percent":10,
               "stock_minimum":"8","update_checks":true,"last_update_attempt_ms":123000,
               "available_release":"v9.8.7","dismissed_release":"v8.7.6",
               "submission_mode":"production","observation_age_ms":30000,
               "ui_scale_percent":200,"ui_language":"de-DE"},
        "game":{"environment_mapping":{"hotfix":"ptu"}}
    }"#;
    fs::write(&path, previous).unwrap();
    let mut store = ConfigFile::new(path.clone());
    let old = store.load().unwrap();
    assert!(old.errors.is_empty());
    assert_eq!(old.settings.ui_scale(), UiScale::Percent100);
    assert_eq!(old.settings.ui_language(), UiLanguage::System);
    assert!(store.migrate().is_err());
    let mut blocked = ConfigFile::new(path.clone()).with_migration_backup(|schema, _| {
        assert_eq!(schema, 6);
        Err(std::io::Error::other("backup unavailable"))
    });
    assert!(blocked.migrate().is_err());
    assert_eq!(fs::read(&path).unwrap(), previous);
    backed_store(path.clone()).migrate().unwrap();
    assert_eq!(
        fs::read(path.with_extension("backup.json")).unwrap(),
        previous
    );
    let mut expected: Value = serde_json::from_slice(previous).unwrap();
    expected["schema_version"] = json!(9);
    expected["app"]["version_stamp_max_age_minutes"] = json!(30);
    expected["app"]["panel_reserve_mib"] = json!(64);
    expected["app"]["ui_scale_percent"] = json!(100);
    expected["app"]["ui_language"] = json!("system");
    let current: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(current, expected);
    let loaded = store.load().unwrap();
    assert!(loaded.errors.is_empty());
    assert_eq!(loaded.settings, old.settings);
    assert_eq!(loaded.settings.update_checks(), UpdateChecks::Enabled);
    store
        .save(&loaded.settings.with_ui_scale(UiScale::Percent175))
        .unwrap();
    expected["app"]["ui_scale_percent"] = json!(175);
    let changed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(changed, expected);
}
