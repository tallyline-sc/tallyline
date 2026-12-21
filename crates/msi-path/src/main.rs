// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Applies the Windows installer's per-user PATH transaction for Tallyline.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use msi_path_guard::{InstallerId, InvalidInstallerId};

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn installer() -> Result<InstallerId, InvalidInstallerId> {
    InstallerId::try_new("Tallyline")
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[expect(
    clippy::disallowed_methods,
    reason = "The MSI protocol requires all 32 status bits and stable ExitCode accepts only u8."
)]
fn main() -> Result<(), InvalidInstallerId> {
    std::process::exit(msi_path_guard::run(&installer()?))
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
mod tests {
    use msi_path_guard::InvalidInstallerId;

    #[test]
    fn all_versions_use_the_same_installer_journal() -> Result<(), InvalidInstallerId> {
        let product = super::installer()?;
        assert_eq!(
            product.state_key(),
            r"Software\Tallyline-Installer\PathOwnership"
        );
        let actions = include_str!("../../../supply-chain/wix/path-guard.xml");
        let search = format!(
            r#"<RegistrySearch Id="PathGuardInvocationBinding" Root="HKCU" Key="{}" Name="Binding" Type="raw" Bitness="always64" />"#,
            product.binding_key()
        );
        let xml = actions.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(xml.matches(&search).count(), 1);
        Ok(())
    }
}
