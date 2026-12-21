// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks the linked MSI against the reviewed action sequences and directory ownership.

use crate::hashlist::sha256_hex;
use msi::{Package, Select, Value};
use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::path::Path;

mod markers;
mod upgrade;

// Independent Windows Installer readback of the fixed, version-independent tables.
const TABLES: &[(&str, &str)] = &[
    (
        "CustomAction",
        "5a5d00ece1041aadebe8d725087bcf1695d84e0bc2fa17a68a161426aac261ae",
    ),
    (
        "InstallExecuteSequence",
        "f9a9d650766bb6b713e3d2c3aa8676cb27ede9f1da5e3acf5e4f868f7b1f110f",
    ),
    (
        "InstallUISequence",
        "f8314979983c335f6b275444cbd57b755465fd9027014ca0acbf6d66991b72e4",
    ),
    (
        "AdminExecuteSequence",
        "732a5b172d0b96c795ccf15a722bb6733cf4c0983d57a487f324cb4a0e596387",
    ),
    (
        "AdminUISequence",
        "d6c9b59b4d874a7f77c2c8bb98b25e383bfc2a711c362c3fb0c73ba97849286a",
    ),
    (
        "AdvtExecuteSequence",
        "55728f2180f4c8b26d29e43e0c9a8585d39ee43c47a0a4d21615b2083ed07329",
    ),
    (
        "RegLocator",
        "ec88cda91b54c3ce588928859798bca6a1dd800eb293617eaac0bf69facd7efc",
    ),
    (
        "AppSearch",
        "c6a52141fabd624b30fd2fd141568d5b6faebac354abf6098e0ff5f4c96596d3",
    ),
    (
        "LaunchCondition",
        "28760f23b3cf2bf17015931968ad77143362b640a9343279457679de7cfdc5bb",
    ),
    (
        "Shortcut",
        "4e21ac7a2f239fe08a312508dd3ad359a5e8153462947015689e6eeff8517162",
    ),
];

pub(super) fn verify(path: &Path, version: &str, files: &[String]) -> io::Result<()> {
    let mut package = msi::open(path)?;
    if package.summary_info().arch() != Some("x64")
        || package.has_table("Environment")
        || package.streams().collect::<BTreeSet<_>>()
            != BTreeSet::from([
                "Binary.PathGuardHelper".into(),
                "Icon.TallylineIcon.exe".into(),
                "cab1.cab".into(),
            ])
    {
        return Err(invalid());
    }
    for &(table, digest) in TABLES {
        if fingerprint(&mut package, table)? != digest {
            return Err(io::Error::other(format!("unexpected MSI table {table}")));
        }
    }
    upgrade::verify(&mut package, version)?;
    markers::verify(&mut package, files)?;
    folders(&mut package)
}

fn invalid() -> io::Error {
    io::Error::other("linked MSI does not match the per-user installer profile")
}

fn fingerprint(package: &mut Package<File>, table: &str) -> io::Result<String> {
    use std::fmt::Write;

    let mut lines = Vec::new();
    for row in package.select_rows(Select::table(table))? {
        let mut line = String::new();
        for index in 0..row.len() {
            if index != 0 {
                line.push('\x1f');
            }
            match &row[index] {
                Value::Null => {}
                Value::Int(number) => write!(line, "{number}").map_err(io::Error::other)?,
                Value::Str(text) if !text.contains(char::is_control) => line.push_str(text),
                Value::Str(_) | Value::Binary => return Err(invalid()),
            }
        }
        lines.push(line);
    }
    lines.sort_unstable();
    Ok(sha256_hex(lines.join("\n").as_bytes()))
}

fn folders(package: &mut Package<File>) -> io::Result<()> {
    for row in package.select_rows(Select::table("Property").columns(&["Property"]))? {
        if matches!(
            row[0].as_str(),
            Some("ALLUSERS" | "CleanupApplication" | "CleanupPrograms")
        ) {
            return Err(invalid());
        }
    }
    let mut parents = Vec::from([
        ("UserPrograms", "LocalAppDataFolder", "Programs"),
        ("ApplicationFolder", "UserPrograms", "Tallyline"),
    ]);
    for row in package.select_rows(Select::table("Directory").columns(&[
        "Directory",
        "Directory_Parent",
        "DefaultDir",
    ]))? {
        let Some(name) = row[2].as_str() else {
            return Err(invalid());
        };
        if let (Some(id), Some(parent)) = (row[0].as_str(), row[1].as_str()) {
            let long = name.rsplit('|').next().ok_or_else(invalid)?;
            parents.retain(|entry| *entry != (id, parent, long));
        }
    }
    let mut created = BTreeSet::from(["ApplicationFolder", "UserPrograms"]);
    for row in
        package.select_rows(Select::table("CreateFolder").columns(&["Directory_", "Component_"]))?
    {
        if row[1].as_str() == Some("Application") {
            created.remove(row[0].as_str().ok_or_else(invalid)?);
        }
    }
    if !parents.is_empty() || !created.is_empty() {
        return Err(invalid());
    }
    removals(package)
}

fn removals(package: &mut Package<File>) -> io::Result<()> {
    const UNINSTALL_ONLY: i32 = 2;
    let mut expected = Vec::from([
        ("RemoveApplication", "CleanupApplication"),
        ("RemovePrograms", "CleanupPrograms"),
    ]);
    let columns = [
        "FileKey",
        "Component_",
        "FileName",
        "DirProperty",
        "InstallMode",
    ];
    for row in package.select_rows(Select::table("RemoveFile").columns(&columns))? {
        let key = row[0].as_str().ok_or_else(invalid)?;
        let component = row[1].as_str().ok_or_else(invalid)?;
        let directory = row[3].as_str().ok_or_else(invalid)?;
        if !row[2].is_null() || row[4].as_int() != Some(UNINSTALL_ONLY) {
            return Err(invalid());
        }
        if component == "Application" {
            let index = expected
                .iter()
                .position(|entry| *entry == (key, directory))
                .ok_or_else(invalid)?;
            expected.swap_remove(index);
        } else {
            let suffix = component.strip_prefix('C').ok_or_else(invalid)?;
            if suffix.len() != 64
                || directory.strip_prefix('D') != Some(suffix)
                || key.strip_prefix('R') != Some(suffix)
            {
                return Err(invalid());
            }
        }
    }
    if expected.is_empty() {
        Ok(())
    } else {
        Err(invalid())
    }
}
