// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Channel evidence from configured screenshot directories.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "support/directory.rs"]
mod directory;
#[path = "screenshot_folder/preview.rs"]
mod preview;
#[path = "screenshot_folder/scanner.rs"]
mod scanner;

use std::io;
use std::path::Path;
use tallyline_adapter_files::api;
use tallyline_game::api::model::GameEnvironment;

fn installation() -> &'static Path {
    if cfg!(windows) {
        Path::new(r"D:\Program Files\Roberts Space Industries")
    } else {
        Path::new("/games/prefix/drive_c/Program Files/Roberts Space Industries")
    }
}

#[test]
fn r_cap_3_q_folder__recognises_the_five_screenshot_directories() {
    for (name, channel) in [
        ("LIVE", GameEnvironment::Live),
        ("HOTFIX", GameEnvironment::Hotfix),
        ("EPTU", GameEnvironment::Eptu),
        ("PTU", GameEnvironment::Ptu),
        ("TECH-PREVIEW", GameEnvironment::TechPreview),
    ] {
        let path = installation()
            .join("StarCitizen")
            .join(name)
            .join("screenshots/");
        assert_eq!(api::screenshot_folder_channel(&path), Some(channel));
    }
}

#[test]
fn r_cap_3_q_folder__an_ambiguous_path_never_selects_an_environment() {
    for suffix in [
        "LIVE/screenshots",
        "StarCitizen_old/LIVE/screenshots",
        "StarCitizen/NOTLIVE/screenshots",
        "StarCitizen/TECH_PREVIEW/screenshots",
        "StarCitizen/PTU/Bin64",
        "StarCitizen/LIVE/screenshots/image.jpg",
        "StarCitizen/PTU/screenshots/subfolder",
        "StarCitizen/PTU/screenshots.backup",
        "../StarCitizen/LIVE/screenshots",
        "abc\0def/StarCitizen/LIVE/screenshots",
    ] {
        assert_eq!(
            api::screenshot_folder_channel(&installation().join(suffix)),
            None,
            "{suffix}"
        );
    }
    assert_eq!(
        api::screenshot_folder_channel(Path::new("StarCitizen/PTU/screenshots")),
        None
    );
}

#[test]
fn r_cap_3_q_folder__directory_spelling_respects_the_host_platform() {
    let path = installation().join("starcitizen/live/ScreenShots");
    assert_eq!(
        api::screenshot_folder_channel(&path),
        cfg!(windows).then_some(GameEnvironment::Live)
    );
    let native = installation().join(r"StarCitizen\PTU\screenshots");
    assert_eq!(
        api::screenshot_folder_channel(&native),
        cfg!(windows).then_some(GameEnvironment::Ptu)
    );
}

#[cfg(unix)]
fn link_directory(area: &Path, target: &str, name: &str) -> io::Result<()> {
    use std::os::unix::fs;
    fs::symlink(area.join(target), area.join(name))
}

#[cfg(windows)]
fn link_directory(area: &Path, target: &str, name: &str) -> io::Result<()> {
    use std::process::Command;

    let output = Command::new("pwsh.exe")
        .current_dir(area)
        .env("FIXTURE_LINK", area.join(name))
        .env("FIXTURE_TARGET", area.join(target))
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "New-Item -ItemType Junction -Path $env:FIXTURE_LINK -Target $env:FIXTURE_TARGET -ErrorAction Stop"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "creating a test junction failed ({}) {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}
