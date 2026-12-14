// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validated Cargo workspace identities shared by architecture and quality checks.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub(crate) fn members(document: &Value) -> Result<BTreeMap<&str, &Value>, String> {
    let packages = document["packages"]
        .as_array()
        .ok_or("metadata has no packages array")?;
    let members = document["workspace_members"]
        .as_array()
        .ok_or("metadata has no workspace_members array")?;
    let mut identities = BTreeMap::new();
    for package in packages {
        let id = nonempty(&package["id"]).ok_or("package has no string id")?;
        let name = nonempty(&package["name"]).ok_or("package has no string name")?;
        if identities.insert(id, (name, package)).is_some() {
            return Err(format!("duplicate package id {id}"));
        }
    }
    let mut selected = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for member in members {
        let id = nonempty(member).ok_or("workspace member is not a string")?;
        if !seen.insert(id) {
            return Err(format!("duplicate workspace member {id}"));
        }
        let &(name, package) = identities
            .get(id)
            .ok_or_else(|| format!("workspace member {id} has no package"))?;
        if selected.insert(name, package).is_some() {
            return Err(format!("duplicate workspace package name {name}"));
        }
    }
    Ok(selected)
}

fn nonempty(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}
