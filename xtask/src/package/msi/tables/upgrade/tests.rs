// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Readback of the two WiX major upgrade ranges and their property bindings.

use msi::{Column, Delete, Expr, Insert, Package, PackageType, Update, Value};
use std::io::{self, Cursor};

const CODE: &str = "{B8E64389-A01F-4C23-9F28-E77312875B38}";
const VERSION: &str = "1.2.3";

fn linked() -> io::Result<Package<Cursor<Vec<u8>>>> {
    let mut package = Package::create(PackageType::Installer, Cursor::new(Vec::new()))?;
    package.create_table(
        "Property",
        vec![
            Column::build("Property").primary_key().id_string(72),
            Column::build("Value").text_string(0),
        ],
    )?;
    package.insert_rows(
        Insert::into("Property")
            .row(vec!["UpgradeCode".into(), CODE.into()])
            .row(vec![
                "ProductCode".into(),
                "{33333333-FFFF-4000-8000-000000000000}".into(),
            ])
            .row(vec!["ProductVersion".into(), VERSION.into()])
            .row(vec!["ProductLanguage".into(), "1033".into()])
            .row(vec![
                "SecureCustomProperties".into(),
                "VI3;WIX_DOWNGRADE_DETECTED;WIX_UPGRADE_DETECTED".into(),
            ]),
    )?;
    package.create_table(
        "Upgrade",
        vec![
            Column::build("UpgradeCode").string(38),
            Column::build("VersionMin").nullable().string(20),
            Column::build("VersionMax").nullable().string(20),
            Column::build("Language").string(255),
            Column::build("Attributes").int16(),
            Column::build("Remove").nullable().string(0),
            Column::build("ActionProperty").primary_key().id_string(72),
        ],
    )?;
    package.insert_rows(
        Insert::into("Upgrade")
            .row(vec![
                CODE.into(),
                VERSION.into(),
                Value::Null,
                "1033".into(),
                Value::Int(2),
                Value::Null,
                "WIX_DOWNGRADE_DETECTED".into(),
            ])
            .row(vec![
                CODE.into(),
                Value::Null,
                VERSION.into(),
                "1033".into(),
                Value::Int(513),
                Value::Null,
                "WIX_UPGRADE_DETECTED".into(),
            ]),
    )?;
    Ok(package)
}

#[test]
fn the_linked_upgrade_rules_match_the_sealed_release() -> io::Result<()> {
    let mut package = linked()?;
    super::verify(&mut package, VERSION)?;
    assert!(super::verify(&mut package, "1.2.4").is_err());
    package.delete_rows(
        Delete::from("Upgrade")
            .with(Expr::col("ActionProperty").eq(Expr::string("WIX_DOWNGRADE_DETECTED"))),
    )?;
    assert!(super::verify(&mut package, VERSION).is_err());
    Ok(())
}

#[test]
fn changed_upgrade_ranges_actions_or_product_properties_stop_packaging() -> io::Result<()> {
    for update in [
        Update::table("Upgrade").set("Attributes", Value::Int(1)),
        Update::table("Upgrade").set("Remove", "Complete".into()),
        Update::table("Upgrade").set("VersionMax", "2.0.0".into()),
        Update::table("Upgrade").set("Language", "1031".into()),
        Update::table("Upgrade").set(
            "UpgradeCode",
            "{B8E64389-A01F-4C23-9F28-E77312875B39}".into(),
        ),
        Update::table("Property")
            .with(Expr::col("Property").eq(Expr::string("SecureCustomProperties")))
            .set(
                "Value",
                "WIX_DOWNGRADE_DETECTED;WIX_UPGRADE_DETECTED_EXTRA".into(),
            ),
        Update::table("Property")
            .with(Expr::col("Property").eq(Expr::string("ProductVersion")))
            .set("Value", "1.2.4".into()),
    ] {
        let mut package = linked()?;
        package.update_rows(update)?;
        assert!(super::verify(&mut package, VERSION).is_err());
    }
    Ok(())
}

#[test]
fn the_linker_cannot_preselect_a_predecessor_or_add_another_range() -> io::Result<()> {
    let mut preset = linked()?;
    preset.insert_rows(
        Insert::into("Property").row(vec!["WIX_UPGRADE_DETECTED".into(), CODE.into()]),
    )?;
    assert!(super::verify(&mut preset, VERSION).is_err());
    let mut extra = linked()?;
    extra.insert_rows(Insert::into("Upgrade").row(vec![
        CODE.into(),
        Value::Null,
        VERSION.into(),
        "1033".into(),
        Value::Int(513),
        Value::Null,
        "OTHER".into(),
    ]))?;
    assert!(super::verify(&mut extra, VERSION).is_err());
    Ok(())
}

#[test]
fn the_path_transaction_requires_a_single_valid_product_code() -> io::Result<()> {
    for code in [
        "{00000000-0000-0000-0000-000000000000}",
        "{33333333-ffff-4000-8000-000000000000}",
        "not-a-guid",
    ] {
        let mut package = linked()?;
        package.update_rows(
            Update::table("Property")
                .with(Expr::col("Property").eq(Expr::string("ProductCode")))
                .set("Value", code.into()),
        )?;
        assert!(super::verify(&mut package, VERSION).is_err());
    }
    let mut missing = linked()?;
    missing.delete_rows(
        Delete::from("Property").with(Expr::col("Property").eq(Expr::string("ProductCode"))),
    )?;
    assert!(super::verify(&mut missing, VERSION).is_err());
    let mut duplicate = linked()?;
    duplicate.insert_rows(Insert::into("Property").row(vec![
        "TestIdentity".into(),
        "{66666666-EEEE-4000-8000-000000000000}".into(),
    ]))?;
    duplicate.update_rows(
        Update::table("Property")
            .with(Expr::col("Property").eq(Expr::string("TestIdentity")))
            .set("Property", "ProductCode".into()),
    )?;
    assert!(super::verify(&mut duplicate, VERSION).is_err());
    Ok(())
}
