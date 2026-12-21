// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validates the linked upgrade ranges consumed by the PATH transaction.

use msi::{Package, Select};
use std::io::{self, Read, Seek};

#[cfg(test)]
mod tests;

const UPGRADE_CODE: &str = "{B8E64389-A01F-4C23-9F28-E77312875B38}";
const NIL_GUID: &str = "{00000000-0000-0000-0000-000000000000}";
const LANGUAGE: &str = "1033";
const UPGRADE: &str = "WIX_UPGRADE_DETECTED";
const DOWNGRADE: &str = "WIX_DOWNGRADE_DETECTED";
const MIGRATE_FEATURES: i32 = 0x001;
const ONLY_DETECT: i32 = 0x002;
const VERSION_MAX_INCLUSIVE: i32 = 0x200;

fn invalid() -> io::Error {
    io::Error::other("linked MSI upgrade rules differ from the sealed release")
}

pub(super) fn verify<F: Read + Seek>(package: &mut Package<F>, version: &str) -> io::Result<()> {
    properties(package, version)?;
    let columns = [
        "UpgradeCode",
        "Language",
        "Remove",
        "ActionProperty",
        "VersionMin",
        "VersionMax",
        "Attributes",
    ];
    let mut expected = vec![
        (
            UPGRADE,
            None,
            Some(version),
            MIGRATE_FEATURES | VERSION_MAX_INCLUSIVE,
        ),
        (DOWNGRADE, Some(version), None, ONLY_DETECT),
    ];
    for row in package.select_rows(Select::table("Upgrade").columns(&columns))? {
        if row["UpgradeCode"].as_str() != Some(UPGRADE_CODE)
            || row["Language"].as_str() != Some(LANGUAGE)
            || !row["Remove"].is_null()
        {
            return Err(invalid());
        }
        let rule = (
            row["ActionProperty"].as_str().ok_or_else(invalid)?,
            boundary(&row["VersionMin"])?,
            boundary(&row["VersionMax"])?,
            row["Attributes"].as_int().ok_or_else(invalid)?,
        );
        let index = expected
            .iter()
            .position(|&entry| entry == rule)
            .ok_or_else(invalid)?;
        expected.swap_remove(index);
    }
    if expected.is_empty() {
        Ok(())
    } else {
        Err(invalid())
    }
}

fn boundary(value: &msi::Value) -> io::Result<Option<&str>> {
    match value {
        msi::Value::Null => Ok(None),
        msi::Value::Str(text) => Ok(Some(text)),
        msi::Value::Int(_) | msi::Value::Binary => Err(invalid()),
    }
}

fn properties<F: Read + Seek>(package: &mut Package<F>, version: &str) -> io::Result<()> {
    let mut required = vec![
        ("UpgradeCode", UPGRADE_CODE),
        ("ProductLanguage", LANGUAGE),
        ("ProductVersion", version),
    ];
    let mut product = false;
    let mut secured = false;
    for row in package.select_rows(Select::table("Property").columns(&["Property", "Value"]))? {
        let name = row["Property"].as_str().ok_or_else(invalid)?;
        let value = row["Value"].as_str().ok_or_else(invalid)?;
        if matches!(name, UPGRADE | DOWNGRADE) {
            return Err(invalid());
        }
        if name == "ProductCode" {
            if product || value == NIL_GUID || !msi::Category::Guid.validate(value) {
                return Err(invalid());
            }
            product = true;
        }
        if name == "SecureCustomProperties" {
            secured = [UPGRADE, DOWNGRADE]
                .iter()
                .all(|key| value.split(';').any(|entry| entry == *key));
        }
        required.retain(|entry| *entry != (name, value));
    }
    if product && secured && required.is_empty() {
        Ok(())
    } else {
        Err(invalid())
    }
}
