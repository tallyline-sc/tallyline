// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed Windows Installer profile for the current user's application and Start menu.

use super::{archive, desktop, path_helper, release_version};
use crate::hashlist;
use std::collections::BTreeSet;
use std::io;
use std::path::Path;

const PATH_ACTIONS: &str = include_str!("../../../supply-chain/wix/path-guard.xml");
const PACKAGE: &str = r#"<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
<Package Name="Tallyline" Manufacturer="Tallyline Project" Version="@VERSION@"
    Language="1033" Codepage="1252" Scope="perUser" UpgradeCode="B8E64389-A01F-4C23-9F28-E77312875B38">
  <MajorUpgrade Schedule="afterInstallInitialize" AllowSameVersionUpgrades="yes"
      DowngradeErrorMessage="A newer Tallyline version is already installed."/>
  <MediaTemplate EmbedCab="yes"/>
  <Property Id="ARPNOMODIFY" Value="1"/>
  <Property Id="LIMITUI" Value="1"/>
  <Property Id="ARPURLINFOABOUT" Value="https://github.com/tallyline-sc/tallyline"/>
  <Launch Condition="NOT ALLUSERS" Message="Install Tallyline for the current user only."/>
  <CustomAction Id="SetCleanupApplication" Property="CleanupApplication" Value="[ApplicationFolder]"/>
  <CustomAction Id="SetCleanupPrograms" Property="CleanupPrograms" Value="[UserPrograms]"/>
  <InstallExecuteSequence>
    <Custom Action="SetCleanupApplication" Sequence="3401" Condition="NOT UPGRADINGPRODUCTCODE AND $Application = 2"/>
    <Custom Action="SetCleanupPrograms" Sequence="3402" Condition="NOT UPGRADINGPRODUCTCODE AND $Application = 2"/>
    <CreateFolders Condition="NOT WIX_UPGRADE_DETECTED"/>
    <RemoveFolders Condition="NOT UPGRADINGPRODUCTCODE"/>
  </InstallExecuteSequence>
"#;
const INSTALL_ROOT: &str = r#"<StandardDirectory Id="LocalAppDataFolder">
  <Directory Id="UserPrograms" Name="Programs">
    <Directory Id="ApplicationFolder" Name="Tallyline">"#;
const START_MENU: &str = r#"</Directory></Directory></StandardDirectory>
<StandardDirectory Id="ProgramMenuFolder">
  <Component Id="StartMenu" Guid="*" Bitness="always64">
    <Shortcut Id="StartMenuShortcut" Name="Tallyline" Description="Star Citizen commodity terminal data client"
        Target="[ApplicationFolder]tallyline.exe" WorkingDirectory="ApplicationFolder" Icon="TallylineIcon.exe" IconIndex="0"/>
    <RegistryValue Root="HKCU" Key="Software\Tallyline-Installer\Components" Name="StartMenu" Type="integer" Value="1" KeyPath="yes"/>
  </Component>
</StandardDirectory>
<Feature Id="Complete" Title="Tallyline" Level="1"><ComponentRef Id="StartMenu"/>"#;

/// Authors a per-user MSI from an exact sealed payload inventory.
///
/// # Errors
/// Returns an error for an invalid release, ambiguous payload or unsafe source path.
pub fn msi_package_authoring(
    payload: &Path,
    version: &str,
    files: &[String],
) -> io::Result<String> {
    release_version(&format!("v{version}"))?;
    let root = payload.parent().ok_or_else(invalid)?;
    let helper = root.join(path_helper::PATH);
    let helper = desktop::escape(helper.to_str().ok_or_else(invalid)?);
    let mut xml = PACKAGE.replace("@VERSION@", version);
    xml.push_str(&desktop::msi_icon_authoring(payload)?);
    xml.push_str(&super::msi_prerequisite_authoring()?);
    xml.push_str(&PATH_ACTIONS.replace("@HELPER@", &helper));
    xml.push_str(INSTALL_ROOT);
    let mut components = String::new();
    validate(files)?;
    directory(payload, "", files, &mut xml, &mut components)?;
    xml.push_str(START_MENU);
    xml.push_str(&components);
    xml.push_str("</Feature></Package></Wix>");
    if xml.contains("$(")
        || xml.contains("!(")
        || xml.contains("<?")
        || payload
            .to_str()
            .is_none_or(|path| path.contains(['<', '>', '"']) || path.chars().any(char::is_control))
    {
        return Err(invalid());
    }
    Ok(xml)
}

fn invalid() -> io::Error {
    io::Error::other("invalid or ambiguous MSI authoring input")
}

fn validate(files: &[String]) -> io::Result<()> {
    const MAX_DIRECTORY_DEPTH: usize = 32;
    let mut seen = BTreeSet::new();
    let mut directories = std::collections::BTreeMap::new();
    for file in files {
        if file.matches('/').count() > MAX_DIRECTORY_DEPTH
            || !file.split('/').all(archive::portable_name)
            || file.eq_ignore_ascii_case(path_helper::PATH)
            || !seen.insert(file.to_lowercase())
        {
            return Err(invalid());
        }
        for (index, _) in file.match_indices('/') {
            let directory = &file[..index];
            if directories
                .insert(directory.to_lowercase(), directory)
                .is_some_and(|other| other != directory)
            {
                return Err(invalid());
            }
        }
    }
    if directories.keys().any(|directory| seen.contains(directory))
        || !files.iter().any(|file| file == "tallyline.exe")
    {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn file_id(file: &str) -> String {
    format!("F{}", hashlist::sha256_hex(file.as_bytes()))
}

fn component_guid(parent: &str) -> String {
    // UUIDv8 reserves the version and variant bits in the product-specific digest.
    let digest = hashlist::sha256_hex(format!("Tallyline/Components/{parent}").as_bytes());
    format!(
        "{}-{}-8{}-8{}-{}",
        &digest[..8],
        &digest[8..12],
        &digest[13..16],
        &digest[17..20],
        &digest[20..32]
    )
}

fn directory(
    payload: &Path,
    parent: &str,
    files: &[String],
    xml: &mut String,
    components: &mut String,
) -> io::Result<()> {
    let digest = hashlist::sha256_hex(parent.as_bytes());
    let component = if parent.is_empty() {
        "Application".to_owned()
    } else {
        format!("C{digest}")
    };
    components.push_str(&format!(r#"<ComponentRef Id="{component}"/>"#));
    let guid = component_guid(parent);
    xml.push_str(&format!(r#"<Component Id="{component}" Guid="{guid}" Bitness="always64">
    <RegistryValue Root="HKCU" Key="Software\Tallyline-Installer\Components" Name="{component}" Type="integer" Value="1" KeyPath="yes"/>
    <CreateFolder/>"#));
    if parent.is_empty() {
        xml.push_str(
            r#"<CreateFolder Directory="UserPrograms"/>
        <RemoveFolder Id="RemoveApplication" Property="CleanupApplication" On="uninstall"/>
        <RemoveFolder Id="RemovePrograms" Property="CleanupPrograms" On="uninstall"/>"#,
        );
    } else {
        xml.push_str(&format!(r#"<RemoveFolder Id="R{digest}" On="uninstall"/>"#));
    }
    let mut children = BTreeSet::new();
    for file in files {
        let Some(relative) = file.strip_prefix(parent) else {
            continue;
        };
        if let Some((child, _)) = relative.split_once('/') {
            children.insert(child);
        } else {
            let path = payload.join(file);
            let source = desktop::escape(path.to_str().ok_or_else(invalid)?);
            let name = desktop::escape(relative);
            let id = file_id(file);
            xml.push_str(&format!(
                r#"<File Id="{id}" Name="{name}" Source="{source}"/>"#
            ));
        }
    }
    xml.push_str("</Component>");
    for child in children {
        let relative = format!("{parent}{child}/");
        let id = hashlist::sha256_hex(relative.as_bytes());
        let name = desktop::escape(child);
        xml.push_str(&format!(r#"<Directory Id="D{id}" Name="{name}">"#));
        directory(payload, &relative, files, xml, components)?;
        xml.push_str("</Directory>");
    }
    Ok(())
}
