// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! State names, accessible copy, symbol assignments and complete colour families.

use super::palette::{PALETTES, Result};
use serde::Deserialize;
use std::collections::BTreeSet;
use tallyline_egui::symbols;

#[derive(Deserialize)]
struct Dictionary {
    states: Vec<State>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct State {
    group: String,
    summary_group: Option<String>,
    id: String,
    label: String,
    accessible_text: String,
    icon: String,
    tokens: String,
    #[serde(default)]
    deprecated: bool,
}

fn verify_colour(id: &str, name: &str) {
    for theme in PALETTES {
        assert!(
            theme.colours.color(name).is_some(),
            "Unknown {} colour {name} for {id}",
            theme.id
        );
    }
}

fn verify_tokens(state: &State) -> Result<()> {
    let id = &state.id;
    let mut parts = state.tokens.split('`');
    assert_eq!(parts.next(), Some(""), "Missing tokens for {id}");
    let mut count = 0;
    while let Some(token) = parts.next() {
        let separator = parts.next().ok_or_else(|| format!("Unclosed token {id}"))?;
        assert!(matches!(separator, "" | ", " | " or "), "{id}: {separator}");
        if let Some(family) = token.strip_suffix("-*") {
            for role in ["fg", "bg", "border"] {
                verify_colour(id, &format!("{family}-{role}"));
            }
        } else {
            verify_colour(id, token);
        }
        count += 1;
    }
    assert!(count > 0, "Missing colour for {id}");
    Ok(())
}

#[test]
fn states_have_distinct_ids_labels_glyphs_and_real_colour_tokens() -> Result<()> {
    let source: Dictionary =
        serde_json::from_str(include_str!("../../../../ui/design-tokens/states.json"))?;
    let groups: BTreeSet<_> = source.states.iter().map(|s| s.group.as_str()).collect();
    assert_eq!(groups.len(), 23);
    assert!(!groups.iter().any(|name| name.trim().is_empty()));
    let mut ids = BTreeSet::new();
    let mut labels = BTreeSet::new();
    let mut glyphs = BTreeSet::new();
    for state in &source.states {
        let id = state.id.as_str();
        let accessible = state.accessible_text.trim_matches('"');
        assert!(ids.insert(id) && !id.is_empty(), "Invalid state ID {id}");
        assert_eq!(state.deprecated, id == "ai-consent-pending", "{id}");
        assert!(
            !state.label.trim().is_empty() && !accessible.trim().is_empty(),
            "Missing visible or accessible text for {id}"
        );
        assert!(labels.insert((&state.group, &state.label)), "{id}");
        verify_tokens(state)?;
        match id {
            "confidence-ok" => assert_eq!(state.icon, "none in cells"),
            "deviation-equal" | "affinity-empty" => assert_eq!(state.icon, "none"),
            _ => {
                let icon = state.icon.trim_matches('`');
                assert_eq!(state.icon, format!("`{icon}`"), "{id}");
                assert!(symbols::ALL.iter().any(|(name, _)| *name == icon), "{id}");
                for group in [Some(state.group.as_str()), state.summary_group.as_deref()]
                    .into_iter()
                    .flatten()
                {
                    assert!(groups.contains(group), "Unknown group {group} for {id}");
                    assert!(glyphs.insert((group, icon)), "Repeated {icon} for {id}");
                }
            }
        }
    }
    assert_eq!(ids.len(), 196);
    assert!(ids.contains("ai-consent-pending"));
    Ok(())
}
