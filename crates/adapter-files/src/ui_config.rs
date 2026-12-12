// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop language and zoom in the application settings document.

use crate::config::SettingsIssue;
use serde_json::{Value, json};
use tallyline_workflows::api::model::{UiLanguage, UiScale};

pub(crate) const INTRODUCED_IN: u64 = 7;

pub(crate) fn language_key(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::System => "system",
        UiLanguage::English => "en-GB",
        UiLanguage::German => "de-DE",
    }
}

pub(crate) fn migrate(document: &mut Value) {
    if let Some(app) = document.get_mut("app").and_then(Value::as_object_mut) {
        app.insert(
            "ui_language".to_owned(),
            json!(language_key(UiLanguage::default())),
        );
        app.insert(
            "ui_scale_percent".to_owned(),
            json!(UiScale::default().percent()),
        );
    }
}

pub(crate) fn load(
    document: &Value,
    version: u64,
    errors: &mut Vec<SettingsIssue>,
) -> (UiLanguage, UiScale) {
    if version < INTRODUCED_IN {
        return (UiLanguage::default(), UiScale::default());
    }
    let app = document.get("app");
    let language = load_language(app.and_then(|app| app.get("ui_language")), errors);
    let scale = load_scale(app.and_then(|app| app.get("ui_scale_percent")), errors);
    (language, scale)
}

fn load_language(value: Option<&Value>, errors: &mut Vec<SettingsIssue>) -> UiLanguage {
    if let Some(tag) = value.and_then(Value::as_str)
        && let Some(language) = UiLanguage::ALL
            .into_iter()
            .find(|&choice| language_key(choice) == tag)
    {
        return language;
    }
    errors.push(SettingsIssue {
        key: "settings.language",
        rejected: match value {
            None => "missing".to_owned(),
            Some(_) => "invalid language".to_owned(),
        },
        default: language_key(UiLanguage::default()),
    });
    UiLanguage::default()
}

fn load_scale(value: Option<&Value>, errors: &mut Vec<SettingsIssue>) -> UiScale {
    if let Some(percent) = value.and_then(Value::as_u64)
        && let Some(scale) = UiScale::ALL
            .into_iter()
            .find(|scale| u64::from(scale.percent()) == percent)
    {
        return scale;
    }
    errors.push(SettingsIssue {
        key: "settings.ui_scale_percent",
        rejected: match value {
            None => "missing".to_owned(),
            Some(Value::Number(number)) => number.to_string(),
            Some(_) => "invalid percentage".to_owned(),
        },
        default: "100",
    });
    UiScale::default()
}
