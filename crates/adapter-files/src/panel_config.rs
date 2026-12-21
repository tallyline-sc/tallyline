// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free space reserved for the application after writing masked working copies.

use crate::config::SettingsIssue;
use serde_json::{Value, json};
use tallyline_workflows::api::model::PanelReserve;

pub(crate) const INTRODUCED_IN: u64 = 8;

pub(crate) fn migrate(document: &mut Value) {
    if let Some(app) = document.get_mut("app").and_then(Value::as_object_mut) {
        app.insert(
            "panel_reserve_mib".to_owned(),
            json!(PanelReserve::default().mib()),
        );
    }
}

pub(crate) fn load(
    document: &Value,
    version: u64,
    errors: &mut Vec<SettingsIssue>,
) -> PanelReserve {
    if version < INTRODUCED_IN {
        return PanelReserve::default();
    }
    let value = document
        .get("app")
        .and_then(|app| app.get("panel_reserve_mib"));
    if let Some(mib) = value.and_then(Value::as_u64)
        && let Some(reserve) = PanelReserve::ALL
            .into_iter()
            .find(|choice| u64::from(choice.mib()) == mib)
    {
        return reserve;
    }
    errors.push(SettingsIssue {
        key: "settings.panel_reserve_mib",
        rejected: match value {
            None => "missing".to_owned(),
            Some(Value::Number(number)) => number.to_string(),
            Some(_) => "invalid reserve".to_owned(),
        },
        default: "64",
    });
    PanelReserve::default()
}
