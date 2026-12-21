// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Registry ownership checks against synthetic linked MSI tables.

use msi::{Column, Delete, Expr, Insert, Package, PackageType, Update, Value};
use std::io::{self, Cursor};

const KEY: &str = r"Software\Tallyline-Installer\Components";

fn linked() -> io::Result<Package<Cursor<Vec<u8>>>> {
    let mut package = Package::create(PackageType::Installer, Cursor::new(Vec::new()))?;
    package.create_table(
        "Component",
        vec![
            Column::build("Component").primary_key().id_string(72),
            Column::build("Directory_").id_string(72),
            Column::build("Attributes").int16(),
            Column::build("KeyPath").nullable().id_string(72),
        ],
    )?;
    package.create_table(
        "Registry",
        vec![
            Column::build("Registry").primary_key().id_string(72),
            Column::build("Root").int16(),
            Column::build("Key").string(255),
            Column::build("Name").nullable().string(255),
            Column::build("Value").nullable().string(0),
            Column::build("Component_").id_string(72),
        ],
    )?;
    for (name, folder, marker) in [
        ("Application", "ApplicationFolder", "AppMarker"),
        ("StartMenu", "ProgramMenuFolder", "ShortcutMarker"),
    ] {
        package.insert_rows(Insert::into("Component").row(vec![
            name.into(),
            folder.into(),
            Value::Int(0x104),
            marker.into(),
        ]))?;
        package.insert_rows(Insert::into("Registry").row(vec![
            marker.into(),
            Value::Int(1),
            KEY.into(),
            name.into(),
            "#1".into(),
            name.into(),
        ]))?;
    }
    Ok(package)
}

#[test]
fn the_sealed_payload_determines_which_markers_are_required() -> io::Result<()> {
    let mut package = linked()?;
    let files = ["tallyline.exe".to_owned()];
    super::verify(&mut package, &files)?;
    assert!(super::verify(&mut package, &["assets/fonts/font.ttf".to_owned()]).is_err());
    package.delete_rows(
        Delete::from("Registry").with(Expr::col("Name").eq(Expr::string("StartMenu"))),
    )?;
    assert!(super::verify(&mut package, &files).is_err());
    Ok(())
}

#[test]
fn an_extra_path_write_or_a_registry_removal_blocks_assembly() -> io::Result<()> {
    let mut extra = linked()?;
    extra.insert_rows(Insert::into("Registry").row(vec![
        "Extra".into(),
        Value::Int(1),
        "Environment".into(),
        "pAtH".into(),
        "#%[ApplicationFolder]".into(),
        "Application".into(),
    ]))?;
    assert!(super::verify(&mut extra, &[]).is_err());
    let mut removal = linked()?;
    removal.create_table(
        "RemoveRegistry",
        vec![Column::build("RemoveRegistry").primary_key().id_string(72)],
    )?;
    assert!(super::verify(&mut removal, &[]).is_err());
    Ok(())
}

#[test]
fn a_marker_is_bound_to_its_own_component_and_exact_user_value() -> io::Result<()> {
    for update in [
        Update::table("Registry").set("Root", Value::Int(2)),
        Update::table("Registry").set("Key", "Environment".into()),
        Update::table("Registry").set("Name", "Path".into()),
        Update::table("Registry").set("Name", Value::Null),
        Update::table("Registry").set("Value", "1".into()),
        Update::table("Registry").set("Component_", "StartMenu".into()),
        Update::table("Component").set("KeyPath", "AppMarker".into()),
        Update::table("Component").set("Attributes", Value::Int(4)),
        Update::table("Component").set("Directory_", "ApplicationFolder".into()),
    ] {
        let mut package = linked()?;
        package.update_rows(update)?;
        assert!(super::verify(&mut package, &[]).is_err());
    }
    Ok(())
}
