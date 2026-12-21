// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import version freshness persists independently of report age and free space.

use super::{AppSettings, AppSettingsStore, ConfigFile, TestDirectory, backed_store};
use serde_json::{Value, json};
use std::fs;
use tallyline_workflows::api::SettingsApplication;
use tallyline_workflows::api::model::{PanelReserve, VersionStampMaxAge};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn schema_eight_seeds_thirty_minutes_only_after_a_backup() -> TestResult {
    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store.save(&AppSettings::default().with_panel_reserve(PanelReserve::Mib128))?;
    let mut old: Value = serde_json::from_slice(&fs::read(&path)?)?;
    old["schema_version"] = json!(8);
    old["app"]["version_stamp_max_age_minutes"] = json!(0);
    old["game"] = json!({"channel_directory":"test"});
    let bytes = serde_json::to_vec(&old)?;
    fs::write(&path, &bytes)?;
    let loaded = store.load()?;
    assert!(loaded.errors.is_empty());
    assert_eq!(loaded.settings.version_stamp_max_age().minutes(), 30);
    assert!(store.migrate().is_err());
    assert_eq!(fs::read(&path)?, bytes);
    backed_store(path.clone()).migrate()?;
    assert_eq!(fs::read(path.with_extension("backup.json"))?, bytes);
    old["schema_version"] = json!(9);
    old["app"]["version_stamp_max_age_minutes"] = json!(30);
    assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path)?)?, old);
    assert_eq!(store.load()?.settings, loaded.settings);
    Ok(())
}

#[test]
fn the_limit_survives_other_writes_without_changing_report_age() -> TestResult {
    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    let original = AppSettings::default();
    store.save(&original)?;
    for minutes in [0, 1, 17, 30] {
        let age = VersionStampMaxAge::new(minutes).ok_or("in range")?;
        let mut application = SettingsApplication::new(store.load()?.settings, store);
        application.change_version_stamp_max_age(age)?;
        application.change_panel_reserve(PanelReserve::Mib128)?;
        store = application.into_store();
        store.change_game_channel("test")?;
        let loaded = ConfigFile::new(path.clone()).load()?;
        assert!(loaded.errors.is_empty());
        assert_eq!(loaded.settings.version_stamp_max_age(), age);
        assert_eq!(
            loaded.settings.observation_age(),
            original.observation_age()
        );
    }
    assert!(VersionStampMaxAge::new(31).is_none());
    Ok(())
}

#[test]
fn invalid_minutes_warn_and_preserve_the_original_file() -> TestResult {
    let directory = TestDirectory::new()?;
    let path = directory.0.join("settings.json");
    let mut store = ConfigFile::new(path.clone());
    store.save(&AppSettings::default())?;
    let mut document: Value = serde_json::from_slice(&fs::read(&path)?)?;
    for (invalid, evidence) in [
        (None, "missing"),
        (Some(json!(31)), "31"),
        (Some(json!(256)), "256"),
        (Some(json!(-1)), "-1"),
        (Some(json!(5.5)), "5.5"),
        (Some(json!("private path")), "invalid duration"),
    ] {
        let app = document["app"].as_object_mut().ok_or("app")?;
        app.remove("version_stamp_max_age_minutes");
        if let Some(value) = invalid {
            app.insert("version_stamp_max_age_minutes".into(), value);
        }
        let bytes = serde_json::to_vec(&document)?;
        fs::write(&path, &bytes)?;
        let loaded = store.load()?;
        assert_eq!(loaded.settings.version_stamp_max_age().minutes(), 30);
        assert_eq!(loaded.errors.len(), 1);
        assert_eq!(
            loaded.errors[0].key,
            "settings.version_stamp_max_age_minutes"
        );
        assert_eq!(loaded.errors[0].rejected, evidence);
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}
