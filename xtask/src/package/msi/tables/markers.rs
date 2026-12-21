// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks the linked Registry key paths against the sealed payload directories.

use msi::{Package, Select};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Seek};

#[cfg(test)]
mod tests;

const CURRENT_USER: i32 = 1;
const REGISTRY_KEY_PATH: i32 = 0x004;
const COMPONENT_64_BIT: i32 = 0x100;
const COMPONENTS_KEY: &str = r"Software\Tallyline-Installer\Components";

fn invalid() -> io::Error {
    io::Error::other("linked MSI component markers differ from the sealed per-user layout")
}

fn components(files: &[String]) -> BTreeMap<String, String> {
    let mut expected = BTreeMap::from([
        ("Application".to_owned(), "ApplicationFolder".to_owned()),
        ("StartMenu".to_owned(), "ProgramMenuFolder".to_owned()),
    ]);
    let mut directories = BTreeSet::new();
    for file in files {
        for (index, _) in file.match_indices('/') {
            directories.insert(&file[..=index]);
        }
    }
    for directory in directories {
        let digest = crate::hashlist::sha256_hex(directory.as_bytes());
        expected.insert(format!("C{digest}"), format!("D{digest}"));
    }
    expected
}

pub(super) fn verify<F: Read + Seek>(package: &mut Package<F>, files: &[String]) -> io::Result<()> {
    if package.has_table("RemoveRegistry") {
        return Err(invalid());
    }
    let mut expected = components(files);
    let mut markers = BTreeMap::new();
    let columns = ["Component", "Directory_", "Attributes", "KeyPath"];
    for row in package.select_rows(Select::table("Component").columns(&columns))? {
        let name = row["Component"].as_str().ok_or_else(invalid)?;
        let (component, folder) = expected.remove_entry(name).ok_or_else(invalid)?;
        let marker = row["KeyPath"].as_str().ok_or_else(invalid)?;
        if row["Directory_"].as_str() != Some(&folder)
            || row["Attributes"].as_int() != Some(REGISTRY_KEY_PATH | COMPONENT_64_BIT)
            || markers.insert(marker.to_owned(), component).is_some()
        {
            return Err(invalid());
        }
    }
    if !expected.is_empty() {
        return Err(invalid());
    }
    let columns = ["Registry", "Root", "Key", "Name", "Value", "Component_"];
    for row in package.select_rows(Select::table("Registry").columns(&columns))? {
        let marker = row["Registry"].as_str().ok_or_else(invalid)?;
        let component = markers.remove(marker).ok_or_else(invalid)?;
        if row["Root"].as_int() != Some(CURRENT_USER)
            || row["Key"].as_str() != Some(COMPONENTS_KEY)
            || row["Name"].as_str() != Some(&component)
            || row["Value"].as_str() != Some("#1")
            || row["Component_"].as_str() != Some(&component)
        {
            return Err(invalid());
        }
    }
    if markers.is_empty() {
        Ok(())
    } else {
        Err(invalid())
    }
}
