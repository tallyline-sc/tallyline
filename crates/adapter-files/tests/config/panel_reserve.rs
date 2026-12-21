// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Storage reserve preferences across application and game configuration writes.

use super::{AppSettings, AppSettingsStore, ConfigFile, TestDirectory, backed_store};
use serde_json::{Value, json};
use std::fs;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn a_schema_seven_upgrade_preserves_the_original_and_seeds_the_reserve() -> TestResult {
    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store.save(&AppSettings::default())?;
    let mut old: Value = serde_json::from_slice(&fs::read(&path)?)?;
    old["schema_version"] = json!(7);
    old["app"]["ui_language"] = json!("de-DE");
    old["app"]["ui_scale_percent"] = json!(175);
    old["app"]["panel_reserve_mib"] = json!(0);
    old["game"] = json!({"channel":"test"});
    let bytes = serde_json::to_vec(&old)?;
    fs::write(&path, &bytes)?;
    assert!(store.load()?.errors.is_empty());
    assert!(store.migrate().is_err());
    assert_eq!(fs::read(&path)?, bytes);
    backed_store(path.clone()).migrate()?;
    assert_eq!(fs::read(path.with_extension("backup.json"))?, bytes);
    let current: Value = serde_json::from_slice(&fs::read(&path)?)?;
    old["schema_version"] = json!(9);
    old["app"]["panel_reserve_mib"] = json!(64);
    assert_eq!(current, old);
    assert!(store.load()?.errors.is_empty());
    Ok(())
}

#[test]
fn the_selected_reserve_survives_language_and_game_changes() -> TestResult {
    use tallyline_workflows::api::SettingsApplication;
    use tallyline_workflows::api::model::{PanelReserve, UiLanguage};

    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store.save(&AppSettings::default())?;
    for reserve in PanelReserve::ALL.into_iter().rev() {
        let loaded = store.load()?;
        assert!(loaded.errors.is_empty());
        let mut application = SettingsApplication::new(loaded.settings, store);
        application.change_panel_reserve(reserve)?;
        application.change_ui_language(UiLanguage::German)?;
        store = application.into_store();
        store.change_game_channel("synthetic-channel")?;
        let reopened: Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(reopened["app"]["panel_reserve_mib"], reserve.mib());
        let loaded = store.load()?;
        assert!(loaded.errors.is_empty());
        assert_eq!(loaded.settings.panel_reserve(), reserve);
    }
    Ok(())
}

#[test]
fn invalid_reserves_fall_back_visibly_without_exposing_arbitrary_text() -> TestResult {
    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store.save(&AppSettings::default())?;
    let mut document: Value = serde_json::from_slice(&fs::read(&path)?)?;
    for (invalid, evidence) in [
        (None, "missing"),
        (Some(json!(0)), "0"),
        (Some(json!(63)), "63"),
        (Some(json!(128.5)), "128.5"),
        (Some(json!(1024)), "1024"),
        (Some(json!("private text")), "invalid reserve"),
    ] {
        match invalid {
            Some(value) => document["app"]["panel_reserve_mib"] = value,
            None => {
                let app = document["app"].as_object_mut().ok_or("missing app")?;
                app.remove("panel_reserve_mib");
            }
        }
        let bytes = serde_json::to_vec(&document)?;
        fs::write(&path, &bytes)?;
        let loaded = store.load()?;
        assert_eq!(loaded.settings.panel_reserve().mib(), 64);
        let [issue] = loaded.errors.as_slice() else {
            return Err("expected one reserve issue".into());
        };
        assert_eq!(issue.key, "settings.panel_reserve_mib");
        assert_eq!(issue.rejected, evidence);
        assert_eq!(issue.default, "64");
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}
