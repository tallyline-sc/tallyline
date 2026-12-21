// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game version freshness for a manual image import.

use crate::config::SettingsIssue;
use serde_json::{Value, json};
use tallyline_workflows::api::model::VersionStampMaxAge;

pub(crate) const INTRODUCED_IN: u64 = 9;
pub(crate) const FIELD: &str = "version_stamp_max_age_minutes";

pub(crate) fn migrate(document: &mut Value) {
    if let Some(app) = document.get_mut("app").and_then(Value::as_object_mut) {
        app.insert(
            FIELD.to_owned(),
            json!(VersionStampMaxAge::default().minutes()),
        );
    }
}

pub(crate) fn load(
    document: &Value,
    version: u64,
    errors: &mut Vec<SettingsIssue>,
) -> VersionStampMaxAge {
    if version < INTRODUCED_IN {
        return VersionStampMaxAge::default();
    }
    let value = document.get("app").and_then(|app| app.get(FIELD));
    if let Some(age) = value
        .and_then(Value::as_u64)
        .and_then(|minutes| u8::try_from(minutes).ok())
        .and_then(VersionStampMaxAge::new)
    {
        return age;
    }
    errors.push(SettingsIssue {
        key: "settings.version_stamp_max_age_minutes",
        rejected: match value {
            None => "missing".to_owned(),
            Some(Value::Number(number)) => number.to_string(),
            Some(_) => "invalid duration".to_owned(),
        },
        default: "30",
    });
    VersionStampMaxAge::default()
}
