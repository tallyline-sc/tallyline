// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Channel evidence from the configured directory name.

use std::path::{Component, Path};
use tallyline_game::api::model::GameEnvironment;

const CHANNELS: [(&str, GameEnvironment); 5] = [
    ("LIVE", GameEnvironment::Live),
    ("HOTFIX", GameEnvironment::Hotfix),
    ("PTU", GameEnvironment::Ptu),
    ("EPTU", GameEnvironment::Eptu),
    ("TECH-PREVIEW", GameEnvironment::TechPreview),
];

/// Recognises an absolute StarCitizen channel screenshot directory without opening it.
/// The result describes its spelling and grants no filesystem access.
#[must_use]
pub fn screenshot_folder_channel(folder: &Path) -> Option<GameEnvironment> {
    if !folder.is_absolute() || folder.as_os_str().as_encoded_bytes().contains(&0) {
        return None;
    }
    let mut parts = folder.components().rev();
    let (
        Some(Component::Normal(images)),
        Some(Component::Normal(channel)),
        Some(Component::Normal(game)),
    ) = (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if !matches_name(images.to_str()?, "screenshots")
        || !matches_name(game.to_str()?, "StarCitizen")
        || parts.any(|part| part == Component::ParentDir)
    {
        return None;
    }
    let channel = channel.to_str()?;
    CHANNELS
        .into_iter()
        .find_map(|(name, value)| matches_name(channel, name).then_some(value))
}

fn matches_name(actual: &str, expected: &str) -> bool {
    if cfg!(windows) {
        actual.eq_ignore_ascii_case(expected)
    } else {
        actual == expected
    }
}
