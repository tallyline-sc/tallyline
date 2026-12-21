// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows Installer ownership, upgrade and PATH action contracts.

#![expect(
    non_snake_case,
    reason = "Requirement tags use the prescribed separator."
)]

use std::path::Path;
use xtask::package;

fn authoring() -> std::io::Result<String> {
    package::msi_package_authoring(
        Path::new("C:/review & source/payload"),
        "1.2.3",
        &[
            "tallyline.exe".into(),
            "assets/branding/tallyline.ico".into(),
        ],
    )
}

#[test]
fn r_nf_2_q_installers__each_product_directory_and_shortcut_belongs_to_the_current_user()
-> std::io::Result<()> {
    let source = authoring()?;
    assert!(source.contains(r#"Scope="perUser""#));
    assert!(source.contains(r#"Schedule="afterInstallInitialize""#));
    assert!(source.contains(r#"AllowSameVersionUpgrades="yes""#));
    assert!(source.contains(r#"Id="LocalAppDataFolder""#));
    assert!(source.contains(r#"Name="Programs""#));
    assert!(source.contains(r#"Target="[ApplicationFolder]tallyline.exe""#));
    assert!(source.contains(r#"Condition="NOT ALLUSERS""#));
    assert!(source.contains(r#"[ApplicationFolder].&quot;"#));
    assert!(source.contains(r#"Property="CleanupApplication" On="uninstall""#));
    assert!(source.contains(r#"Property="CleanupPrograms" On="uninstall""#));
    assert_eq!(
        source
            .matches("NOT UPGRADINGPRODUCTCODE AND $Application = 2")
            .count(),
        2
    );
    assert_eq!(
        source.matches("<Component ").count(),
        source.matches(r#"<RegistryValue Root="HKCU""#).count()
    );
    assert!(!source.contains(r#"Id="Application" Guid="*""#));
    assert!(!source.contains("ProgramFiles64Folder"));
    assert!(!source.contains("<RemoveFile "));
    assert!(!source.contains("<Environment "));
    Ok(())
}

#[test]
fn r_nf_2_q_installers__binds_the_helper_to_the_product_and_one_transaction() -> std::io::Result<()>
{
    let source = authoring()?;
    assert!(source.contains(r#"Id="PathGuardPackageCode" Value="UNSTAMPED""#));
    assert!(source.contains(r#"Key="Software\Tallyline-Installer\PathOwnership\Invocation""#));
    assert!(source.contains(r#"Binary Id="PathGuardHelper""#));
    assert!(source.contains("tallyline-msi-path.exe"));
    assert!(source.contains(r#"Action="PathGuardRollback" Sequence="1530""#));
    assert!(source.contains(r#"Action="PathGuardApply" Sequence="6420""#));
    assert_eq!(source.matches(r#"Return="ignore""#).count(), 2);
    assert_eq!(source.matches(r#"ExeCommand="notify""#).count(), 2);
    assert!(!source.contains("ExampleRollback"));
    Ok(())
}

#[test]
fn r_nf_2_q_installers__refuses_injected_or_ambiguous_installer_sources() {
    for unsafe_path in ["$(Source)", "!(bind.name)", "C:/sample/<?include other?>"] {
        assert!(
            package::msi_package_authoring(
                Path::new(unsafe_path),
                "1.2.3",
                &["tallyline.exe".into()]
            )
            .is_err()
        );
    }
    for bad in [
        "../other",
        "another\\file",
        "tallyline.exe",
        "TALLYLINE.EXE",
        "tallyline.exe/subfile",
        "installer/tallyline-msi-path.exe",
    ] {
        assert!(
            package::msi_package_authoring(
                Path::new("payload"),
                "1.2.3",
                &["tallyline.exe".into(), bad.into()]
            )
            .is_err()
        );
    }
}
