// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Side-by-side symbol and label registers with spreadsheet exports.

use super::data::{CUSTOM, Catalogue, SIZES, Set, Usage};
use crate::{Result, escape};
use std::fmt::Write as _;

fn csv(fields: &[&str]) -> String {
    let columns = fields
        .iter()
        .map(|field| {
            let prefix = if field.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']) {
                "'"
            } else {
                ""
            };
            format!("\"{prefix}{}\"", field.replace('"', "\"\""))
        })
        .collect::<Vec<_>>();
    columns.join(",") + "\r\n"
}

fn origin<'a>(catalogue: &'a Catalogue, name: &str) -> &'a str {
    match name {
        "" => "Unmarked",
        CUSTOM => "Tallyline drawing",
        _ => &catalogue.tabler_label,
    }
}

fn proof(c: &Catalogue, name: &str, set: Set) -> Result<String> {
    if name.is_empty() {
        return Ok("<span class=\"blank\">No mark</span>".into());
    }
    let mut html = String::new();
    for size in SIZES {
        let icon = c.draw(set, name, size)?;
        write!(html, "<span>{icon}</span>")?;
    }
    Ok(html)
}

fn half(c: &Catalogue, name: &str, set: Set) -> Result<String> {
    let label = match set {
        Set::Material => "Material",
        Set::Tabler => "Tabler",
    };
    let name_text = if name == CUSTOM {
        format!(r#"<a href="gamepad-off.svg">{name}</a> <b class="flag">Custom</b>"#)
    } else {
        name.to_string()
    };
    Ok(format!(
        r#"<div class="half"><span class="mobile">{label}</span><div class="sizes">{}</div><code>{name_text}</code></div>"#,
        proof(c, name, set)?
    ))
}

pub(super) fn register(c: &Catalogue) -> Result<(String, String)> {
    let mut export = csv(&[
        "material",
        "codepoint",
        "icon",
        "source",
        "state_uses",
        "navigation_uses",
        "context_overrides",
    ]);
    let mut body = String::new();
    let mut previous = ' ';
    let mut jump = String::new();
    for (&old, &new) in &c.names {
        let letter = old
            .chars()
            .next()
            .ok_or("Missing Material name")?
            .to_ascii_uppercase();
        if previous != letter {
            write!(jump, r##"<a href="#letter-{letter}">{letter}</a>"##)?;
            write!(
                body,
                r#"<h3 id="letter-{letter}" tabindex="-1">{letter}</h3>"#
            )?;
            previous = letter;
        }
        let count = |rows: &[Usage]| rows.iter().filter(|row| row.old == old).count().to_string();
        let mut variants = String::new();
        let other = c
            .states
            .iter()
            .chain(&c.navigation)
            .filter(|row| row.old == old && c.context_change(row));
        let mut total = 0;
        for row in other {
            let label = escape(&row.label);
            let name = &row.token;
            let icon = half(c, row.icon, Set::Tabler)?;
            write!(
                variants,
                r#"<div class="variant"><div class="meaning"><strong>{label}</strong><code>{name}</code></div>{icon}</div>"#
            )?;
            total += 1;
        }
        let material = half(c, old, Set::Material)?;
        let proposal = half(c, new, Set::Tabler)?;
        if total == 0 {
            write!(body, r#"<div class="pair">{material}{proposal}</div>"#)?;
        } else {
            write!(
                body,
                r#"<details class="cases"><summary class="pair">{material}{proposal}<span class="flag" aria-label="{total} context changes">+{total}</span></summary>{variants}</details>"#
            )?;
        }
        export += &csv(&[
            old,
            &c.code(old),
            new,
            origin(c, new),
            &count(&c.states),
            &count(&c.navigation),
            &total.to_string(),
        ]);
    }
    Ok((
        format!(r#"<div class="letters" aria-label="Initial letter">{jump}</div>{body}"#),
        export,
    ))
}

pub(super) fn contexts(c: &Catalogue, rows: &[Usage], prefix: &str) -> Result<(String, String)> {
    let mut export = csv(&[
        "token",
        "group",
        "label",
        "material",
        "codepoint",
        "base",
        "icon",
        "source",
        "context_override",
    ]);
    let mut body = String::new();
    let mut previous = "";
    let mut jump = String::new();
    let mut count = 0;
    for (index, row) in rows.iter().enumerate() {
        let changed = c.context_change(row);
        let tag = if changed {
            count += 1;
            r#"<b class="flag">Context</b>"#
        } else {
            ""
        };
        let group = row.group.as_str();
        if group != previous {
            if index > 0 {
                body.push_str("</div>");
            }
            let title = group
                .rsplit(" / ")
                .next()
                .unwrap_or(group)
                .split(" (")
                .next()
                .unwrap_or(group);
            let title = match title {
                "Report ID mapping and per-row withdrawal" => "IDs and withdrawals",
                "Game version, game log, faction affinity, staff notice" => {
                    "Game version and log, faction and notices"
                }
                "Capture states before and after the scan" => "Before and after scanning",
                title => title,
            };
            let target = format!("{prefix}-{index}");
            let key = escape(title);
            write!(jump, r##"<a href="#{target}">{key}</a>"##)?;
            write!(
                body,
                r#"<div class="group"><h3 id="{target}" tabindex="-1">{key}</h3>"#
            )?;
            previous = group;
        }
        let base = c.names.get(row.old).copied().unwrap_or_default();
        let class = if changed { " split" } else { "" };
        let label = escape(&row.label);
        let token = &row.token;
        let old = half(c, row.old, Set::Material)?;
        let proposed = half(c, row.icon, Set::Tabler)?;
        write!(
            body,
            r#"<div class="pair context{class}"><div class="meaning"><strong>{label}</strong> {tag}<code>{token}</code></div>{old}{proposed}</div>"#
        )?;
        export += &csv(&[
            token,
            group,
            &row.label,
            row.old,
            &c.code(row.old),
            base,
            row.icon,
            origin(c, row.icon),
            if changed { "yes" } else { "no" },
        ]);
    }
    body.push_str("</div>");
    let links = if prefix == "state" {
        format!(
            r#"<details class="jump"><summary>Jump to a group</summary><div>{jump}</div></details>"#
        )
    } else {
        String::new()
    };
    Ok((
        format!(
            r#"<label class="filter"><input type="checkbox"> Only context changes ({count})</label>{links}{body}"#
        ),
        export,
    ))
}
