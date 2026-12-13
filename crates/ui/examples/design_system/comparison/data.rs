// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Joins historical Material names to the live state and navigation catalogues.

use crate::Result;
use crate::catalogue::Dictionary;
use std::collections::{BTreeMap, BTreeSet};
use tallyline_egui::symbols::{self, Symbol};

pub(super) const CUSTOM: &str = "gamepad-off";
pub(super) const SIZES: [u8; 3] = [16, 20, 24];

#[derive(Clone, Copy)]
pub(super) enum Set {
    Material,
    Tabler,
}

pub(super) struct Usage {
    pub group: String,
    pub token: String,
    pub label: String,
    pub old: &'static str,
    pub icon: &'static str,
}

pub(super) struct Catalogue {
    pub tabler_label: String,
    codes: BTreeMap<&'static str, &'static str>,
    symbols: BTreeMap<&'static str, Symbol>,
    pub names: BTreeMap<&'static str, &'static str>,
    pub states: Vec<Usage>,
    pub navigation: Vec<Usage>,
}

fn fields<const N: usize>(line: &'static str) -> Result<[&'static str; N]> {
    line.split(',')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| format!("Invalid mapping row {line}").into())
}

fn states(symbols: &BTreeMap<&str, Symbol>) -> Result<Vec<Usage>> {
    let source: Dictionary =
        serde_json::from_str(include_str!("../../../../../ui/design-tokens/states.json"))?;
    let mut previous = BTreeMap::new();
    for line in include_str!("legacy-states.csv").lines().skip(1) {
        let [token, old] = fields(line)?;
        if previous.insert(token, old).is_some() {
            return Err(format!("Duplicate state {token}").into());
        }
    }
    let mut rows = Vec::new();
    for state in source.states.into_iter().filter(|s| !s.deprecated) {
        let token = format!("state.{}", state.id);
        let old = previous
            .remove(token.as_str())
            .ok_or_else(|| format!("Missing {token}"))?;
        let icon = match state.icon.trim_matches('`') {
            "none" | "none in cells" if old.is_empty() => "",
            key => symbols
                .get(key)
                .ok_or_else(|| format!("Unmapped {key}"))?
                .name(),
        };
        rows.push(Usage {
            group: state.group,
            token,
            label: state.label,
            old,
            icon,
        });
    }
    if !previous.is_empty() {
        return Err("Unexpected historical state".into());
    }
    Ok(rows)
}

fn navigation() -> Result<Vec<Usage>> {
    let mut rows = Vec::new();
    for line in include_str!("../../../../../ui/design-tokens/navigation.csv")
        .lines()
        .skip(1)
    {
        let [token, label, old, icon] = fields(line)?;
        let group = match token.split('.').nth(1) {
            Some("desktop") => "Desktop",
            Some("gallery") => "Design system",
            _ => return Err(format!("Unknown navigation area {token}").into()),
        };
        rows.push(Usage {
            group: group.into(),
            token: token.into(),
            label: label.into(),
            old,
            icon,
        });
    }
    Ok(rows)
}

impl Catalogue {
    pub fn load() -> Result<Self> {
        let symbols: BTreeMap<_, _> = symbols::ALL.iter().copied().collect();
        let mut codes = BTreeMap::new();
        let mut names = BTreeMap::new();
        for line in include_str!("../../../../../ui/design-tokens/icon-mapping.csv")
            .lines()
            .skip(1)
        {
            let [old, code, icon] = fields(line)?;
            let hex = code.strip_prefix("U+").ok_or("Missing Unicode prefix")?;
            u16::from_str_radix(hex, 16)?;
            if codes.insert(old, hex).is_some() {
                return Err(format!("Duplicate Material name {old}").into());
            }
            names.insert(old, icon);
        }
        let states = states(&symbols)?;
        let navigation = navigation()?;
        let mut used = names.values().copied().collect::<BTreeSet<_>>();
        for row in states
            .iter()
            .chain(&navigation)
            .filter(|row| !row.old.is_empty())
        {
            if !codes.contains_key(row.old) {
                return Err(format!("Unknown Material name {}", row.old).into());
            }
            used.insert(row.icon);
        }
        if !used.into_iter().eq(symbols.keys().copied()) {
            return Err("Comparison and desktop catalogues disagree".into());
        }
        Ok(Self {
            tabler_label: crate::tabler_label(),
            codes,
            names,
            symbols,
            states,
            navigation,
        })
    }

    pub fn code(&self, name: &str) -> String {
        self.codes
            .get(name)
            .map(|hex| format!("U+{hex}"))
            .unwrap_or_default()
    }

    pub fn draw(&self, set: Set, name: &str, size: u8) -> Result<String> {
        match set {
            Set::Material => {
                let code = self
                    .codes
                    .get(name)
                    .ok_or_else(|| format!("Missing glyph {name}"))?;
                Ok(format!(
                    r#"<i class="sz{size}" aria-hidden="true">&#x{code};</i>"#
                ))
            }
            Set::Tabler => {
                let symbol = self
                    .symbols
                    .get(name)
                    .ok_or_else(|| format!("Missing symbol {name}"))?;
                Ok(crate::sized_icon(*symbol, size))
            }
        }
    }

    pub fn sample(&self, set: Set, old: &str, size: u8) -> Result<String> {
        let name = match set {
            Set::Material => old,
            Set::Tabler => self
                .names
                .get(old)
                .ok_or_else(|| format!("Missing mapping {old}"))?,
        };
        self.draw(set, name, size)
    }

    pub fn context_change(&self, row: &Usage) -> bool {
        !row.old.is_empty() && self.names.get(row.old).copied() != Some(row.icon)
    }
}
