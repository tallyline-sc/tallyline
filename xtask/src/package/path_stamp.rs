// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Binds the PATH helper's private property to the linked MSI package code.

use msi::{Expr, Package, PackageType, Select, Update, Value};
use std::fs::File;
use std::io;
use std::path::Path;

const PLACEHOLDER: &str = "UNSTAMPED";

/// Copies the linked package code into the reserved property before signing.
///
/// # Errors
/// Returns an error for an invalid link output, a reused property or a failed readback.
pub(super) fn stamp(path: &Path) -> io::Result<()> {
    let mut package = msi::open_rw(path)?;
    let code = package_code(&package)?;
    require_guard(&mut package, &Value::from(PLACEHOLDER))?;
    package.update_rows(
        Update::table("Property")
            .with(guard())
            .with(Expr::col("Value").eq(Expr::string(PLACEHOLDER)))
            .set("Value", code),
    )?;
    package.flush()?;
    drop(package);
    verify(path)
}

/// Checks the private property against the linked MSI summary without writing.
///
/// # Errors
/// Returns an error for an unreadable, signed or inconsistent installer.
pub(super) fn verify(path: &Path) -> io::Result<()> {
    let mut package = msi::open(path)?;
    let code = package_code(&package)?;
    require_guard(&mut package, &code)
}

fn package_code(package: &Package<File>) -> io::Result<Value> {
    if package.package_type() != PackageType::Installer || package.has_digital_signature() {
        return Err(io::Error::other("expected an unsigned MSI installer"));
    }
    package
        .summary_info()
        .uuid()
        .filter(|code| !code.is_nil())
        .map(Value::from)
        .ok_or_else(|| io::Error::other("missing or invalid MSI PackageCode"))
}

fn guard() -> Expr {
    Expr::col("Property").eq(Expr::string("PathGuardPackageCode"))
}

fn require_guard(package: &mut Package<File>, expected: &Value) -> io::Result<()> {
    let mut rows = package.select_rows(Select::table("Property").with(guard()))?;
    let (Some(row), None) = (rows.next(), rows.next()) else {
        return Err(io::Error::other(
            "expected exactly one PathGuardPackageCode",
        ));
    };
    if !row.has_column("Value") || row["Value"] != *expected {
        return Err(io::Error::other("unexpected PathGuardPackageCode value"));
    }
    Ok(())
}

#[cfg(test)]
#[expect(
    non_snake_case,
    reason = "requirement traceability uses double underscores"
)]
mod tests {
    use crate::scratch::Scratch;
    use msi::{
        CodePage, Column, Delete, Insert, LanguageId, Package, PackageType, Select, Update, Value,
    };
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;

    const CODE: &str = "{379A9B51-981B-4272-9A2D-A405392C3563}";

    fn installer(path: &Path) -> io::Result<()> {
        let mut package = Package::create(PackageType::Installer, File::create_new(path)?)?;
        package.set_database_codepage(CodePage::Windows1252);
        let info = package.summary_info_mut();
        info.set_arch("x64");
        info.set_languages(&[LanguageId::from_tag("en-US")]);
        info.set_codepage(CodePage::Windows1252);
        info.set_uuid(CODE.parse().expect("valid fixture package code"));
        package.create_table(
            "Property",
            vec![
                Column::build("Property").primary_key().id_string(72),
                Column::build("Value").text_string(0),
            ],
        )?;
        package.insert_rows(
            Insert::into("Property")
                .row(vec![
                    Value::from("PathGuardPackageCode"),
                    Value::from("UNSTAMPED"),
                ])
                .row(vec![Value::from("ProductName"), Value::from("Tallyline™")]),
        )?;
        package.flush()
    }

    #[test]
    fn r_nf_2_q_installers__stamp_preserves_linked_metadata() -> io::Result<()> {
        let scratch = Scratch::new();
        let path = scratch.path().join("linked.msi");
        installer(&path)?;
        super::stamp(&path)?;
        super::verify(&path)?;
        let mut package = msi::open(&path)?;
        let info = package.summary_info();
        assert_eq!(info.uuid(), Some(CODE.parse().expect("valid package code")));
        assert_eq!(info.arch(), Some("x64"));
        assert_eq!(info.languages(), [LanguageId::from_tag("en-US")]);
        assert_eq!(info.codepage(), CodePage::Windows1252);
        assert_eq!(package.database_codepage(), CodePage::Windows1252);
        let mut rows = package.select_rows(Select::table("Property"))?;
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.next().expect("guard property")["Value"].as_str(),
            Some(CODE)
        );
        assert_eq!(
            rows.next().expect("product name")["Value"].as_str(),
            Some("Tallyline™")
        );
        Ok(())
    }

    fn assert_refused(path: &Path) -> io::Result<()> {
        let original = fs::read(path)?;
        assert!(super::verify(path).is_err());
        assert!(super::stamp(path).is_err());
        assert_eq!(fs::read(path)?, original, "refusal must not change the MSI");
        Ok(())
    }

    #[test]
    fn r_nf_2_q_installers__stamp_requires_a_single_reserved_row() -> io::Result<()> {
        let scratch = Scratch::new();
        let path = scratch.path().join("duplicate.msi");
        installer(&path)?;
        let mut package = msi::open_rw(&path)?;
        package.update_rows(
            Update::table("Property").set("Property", Value::from("PathGuardPackageCode")),
        )?;
        package.flush()?;
        drop(package);
        assert_refused(&path)?;

        let path = scratch.path().join("absent.msi");
        installer(&path)?;
        let mut package = msi::open_rw(&path)?;
        package.delete_rows(Delete::from("Property"))?;
        package.flush()?;
        drop(package);
        assert_refused(&path)
    }

    #[test]
    fn r_nf_2_q_installers__stamp_requires_a_package_code() -> io::Result<()> {
        let scratch = Scratch::new();
        let path = scratch.path().join("absent-code.msi");
        installer(&path)?;
        let mut package = msi::open_rw(&path)?;
        package.summary_info_mut().clear_uuid();
        package.flush()?;
        drop(package);
        assert_refused(&path)
    }

    #[test]
    fn r_nf_2_q_installers__stamp_rejects_reuse_and_a_changed_package_code() -> io::Result<()> {
        let scratch = Scratch::new();
        let path = scratch.path().join("changed.msi");
        installer(&path)?;
        assert!(super::verify(&path).is_err());
        super::stamp(&path)?;
        assert!(super::stamp(&path).is_err());
        super::verify(&path)?;

        let mut package = msi::open_rw(&path)?;
        let replacement = "{0CD4A9D4-6106-488B-BAC8-ACBDE6A121BC}";
        package
            .summary_info_mut()
            .set_uuid(replacement.parse().expect("replacement package code"));
        package.flush()?;
        drop(package);
        assert_refused(&path)
    }
}
