// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Native Windows smoke test with a synthetic token and the approved WiX inventory.

use crate::package::{self, Target, verify};
use std::fs;
use std::io;
use std::path::PathBuf;

#[test]
#[ignore = "requires Windows test input with a full application payload, static helper and approved WiX"]
fn native_msi_round_trip() -> io::Result<()> {
    let root = PathBuf::from(
        std::env::var_os("TALLYLINE_MSI_TEST_DIR")
            .ok_or_else(|| io::Error::other("missing TALLYLINE_MSI_TEST_DIR"))?,
    );
    let output = root.join("result");
    fs::create_dir(&output)?;
    let stage = output.join("stage");
    let seal = package::prepare(
        &root.join("input"),
        &root.join("tools"),
        &stage,
        Target::Windows,
        "v0.0.0",
    )?;
    let description = verify::read(&stage, &seal)?;
    let fixture = output.join("fixture.txt");
    fs::write(&fixture, b"FixtureOnly-Nonsecret-Msi-Round-Trip")?;
    let payload = stage.join("payload");
    let mut token = fs::File::create_new(payload.join("tallyline-app-token"))?;
    io::copy(&mut fs::File::open(&fixture)?, &mut token)?;
    drop(token);
    super::build(&stage, &description, &fixture, &output)?;
    package::write_archive("zip", &payload, &output.join("tallyline-windows.zip"))?;
    let files = super::payload_paths(&description)?;
    let tampered = output.join("changed.msi");
    for update in [
        msi::Update::table("Upgrade").set("ActionProperty", "UNEXPECTED".into()),
        msi::Update::table("Property")
            .with(msi::Expr::col("Property").eq(msi::Expr::string("ProductVersion")))
            .set("Value", "1.2.3".into()),
        msi::Update::table("Property")
            .with(msi::Expr::col("Property").eq(msi::Expr::string("ProductCode")))
            .set("Value", "{00000000-0000-0000-0000-000000000000}".into()),
        msi::Update::table("RemoveFile").set("DirProperty", "ApplicationFolder".into()),
        msi::Update::table("Registry")
            .with(msi::Expr::col("Name").eq(msi::Expr::string("Application")))
            .set("Key", "Environment".into())
            .set("Name", "pAtH".into()),
        msi::Update::table("InstallExecuteSequence").set("Condition", "1".into()),
        msi::Update::table("CustomAction").set("Target", "unapproved".into()),
    ] {
        fs::copy(output.join("tallyline-windows.msi"), &tampered)?;
        let mut package = msi::open_rw(&tampered)?;
        package.update_rows(update)?;
        package.flush()?;
        drop(package);
        assert!(super::tables::verify(&tampered, &description.version, &files).is_err());
    }
    Ok(())
}
