// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resolves the repository's sRGB subset and checks every native colour.

use egui::Color32;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use tallyline_egui::Theme;
use tallyline_egui::tokens::{self, ThemeColors};

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub id: &'static str,
    pub colours: &'static ThemeColors,
    pub pairings: Theme,
}

pub(super) const PALETTES: [Palette; 4] = [
    Palette {
        id: "dark",
        colours: Theme::Dark.palette(),
        pairings: Theme::Dark,
    },
    Palette {
        id: "light",
        colours: Theme::Light.palette(),
        pairings: Theme::Light,
    },
    Palette {
        id: "high-contrast",
        colours: Theme::HighContrast.palette(),
        pairings: Theme::HighContrast,
    },
    Palette {
        id: "light-high-contrast",
        colours: &tokens::LIGHT_HIGH_CONTRAST,
        pairings: Theme::HighContrast,
    },
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Srgb {
    color_space: String,
    components: [f64; 3],
    hex: String,
    alpha: f64,
}

fn resolve<'a>(colours: &'a Value, mut name: &'a str) -> Result<Srgb> {
    let mut visited = BTreeSet::new();
    while visited.insert(name) {
        let value = colours
            .get(name)
            .and_then(|token| token.get("$value"))
            .ok_or_else(|| format!("Missing colour {name}"))?;
        if let Some(alias) = value.as_str() {
            name = alias
                .strip_prefix("{color.")
                .and_then(|s| s.strip_suffix('}'))
                .ok_or("Invalid alias")?;
        } else {
            return Ok(Srgb::deserialize(value)?);
        }
    }
    Err(format!("Cyclic colour alias at {name}").into())
}

#[test]
fn every_native_colour_matches_the_dtcg_channels_and_alpha() -> Result<()> {
    let snapshot: Value = serde_json::from_str(include_str!("../../../egui/design/tokens.json"))?;
    let mut names = None;
    for Palette {
        id,
        colours: native,
        pairings,
    } in PALETTES
    {
        let colours = snapshot
            .pointer(&format!("/themes/{id}/color"))
            .ok_or("Missing theme")?;
        let keys: BTreeSet<_> = colours
            .as_object()
            .ok_or("Missing colours")?
            .keys()
            .filter(|name| !name.starts_with('$'))
            .collect();
        assert_eq!(keys.len(), 99, "{id} colour inventory");
        if let Some(expected) = &names {
            assert_eq!(expected, &keys, "{id} token names");
        }
        for name in &keys {
            let value = resolve(colours, name)?;
            assert_eq!(value.color_space, "srgb");
            let [r, g, b] = value
                .components
                .map(|channel| (channel * 255.0).round() as u8);
            assert_eq!(value.hex, format!("#{r:02x}{g:02x}{b:02x}"), "{id} {name}");
            assert!(
                value
                    .components
                    .iter()
                    .chain([&value.alpha])
                    .all(|n| (0.0..=1.0).contains(n))
            );
            if pairings == Theme::HighContrast || name.as_str() != "scrim" {
                assert_eq!(value.alpha, 1.0, "{id} {name}");
            }
            let expected =
                Color32::from_rgba_unmultiplied(r, g, b, (value.alpha * 255.0).round() as u8);
            assert_eq!(native.color(name), Some(expected), "{id} {name}");
        }
        names = Some(keys);
    }
    Ok(())
}

#[test]
fn resolver_selects_each_supported_theme_and_the_base_set() -> Result<()> {
    let source: Value = serde_json::from_str(include_str!(
        "../../../../ui/design-tokens/tokens.resolver.json"
    ))?;
    assert_eq!(
        source
            .pointer("/sets/base/sources/0/$ref")
            .and_then(Value::as_str),
        Some("base.tokens.json")
    );
    let contexts = source
        .pointer("/modifiers/theme/contexts")
        .and_then(Value::as_object)
        .ok_or("Missing theme contexts")?;
    assert_eq!(contexts.len(), PALETTES.len());
    for Palette { id, .. } in PALETTES {
        let references = contexts.get(id).ok_or_else(|| format!("Missing {id}"))?;
        let expected = format!("theme-{id}.tokens.json");
        assert_eq!(
            references.pointer("/0/$ref").and_then(Value::as_str),
            Some(expected.as_str())
        );
    }
    Ok(())
}
