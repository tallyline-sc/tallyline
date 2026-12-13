// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the offline comparison from versioned assignments and embedded outlines.

mod data;
mod registers;

use crate::{Result, escape};
use data::{Catalogue, SIZES, Set};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn sample(c: &Catalogue, set: Set) -> Result<String> {
    let (heading, status) = match set {
        Set::Tabler => (c.tabler_label.as_str(), "Current"),
        Set::Material => ("Material Symbols Rounded", "Previous"),
    };
    let icon = |old: &str, size| c.sample(set, old, size);
    let mut list = String::new();
    for (class, name, price, old, label) in [
        ("ok", "Agricultural Supplies", "1,124", "", "Matches UEX"),
        ("minor", "Carbon", "2,368", "compare_arrows", "Minor +1.2%"),
        (
            "major",
            "Carbon-Silk",
            "1,315",
            "crisis_alert",
            "Major +26.2%",
        ),
        ("missing", "Diamond", "3,128", "fiber_new", "No reference"),
        ("correct", "Astatine", "—", "edit_square", "Correct price"),
    ] {
        let mark = if old.is_empty() {
            String::new()
        } else {
            icon(old, 16)?
        };
        write!(
            list,
            r#"<tr class="{class}"><th scope="row">{name}</th><td class="num">{price}</td><td><span class="marker">{mark}{label}</span></td></tr>"#
        )?;
    }
    let file = icon("edit_note", 20)?;
    let game = icon("videogame_asset_off", 16)?;
    let online = icon("cloud", 16)?;
    Ok(format!(
        r#"<article class="sample"><h3>{heading}<small>{status}</small></h3>
    <div class="window"><div class="report">{file}<strong>Area18 · TDD</strong><span>Draft</span></div>
    <table><thead><tr><th>Commodity</th><th class="price">aUEC / SCU</th><th>Review</th></tr></thead><tbody>{list}</tbody></table>
    <div class="status"><span>{online}Online</span><span>{game}Game closed</span></div></div></article>"#
    ))
}

fn tools(c: &Catalogue) -> Result<String> {
    let mut result = String::new();
    for (old, label) in [
        ("add", "Add"),
        ("edit", "Edit"),
        ("attach_file", "Attach"),
        ("undo", "Undo"),
        ("send", "Send"),
        ("delete", "Delete"),
        ("zoom_in", "Zoom in"),
        ("settings", "Settings"),
    ] {
        let mut sides = String::new();
        for size in SIZES {
            write!(
                sides,
                r#"<span class="at{size}">{} {}</span>"#,
                c.sample(Set::Material, old, size)?,
                c.sample(Set::Tabler, old, size)?
            )?;
        }
        write!(
            result,
            r#"<div class="tool">{sides}<span>{label}</span></div>"#
        )?;
    }
    Ok(result)
}

fn game(c: &Catalogue) -> Result<String> {
    let mut result = String::new();
    for (new, label) in [
        ("device-gamepad-2", "Game running"),
        ("gamepad-off", "Game closed"),
    ] {
        write!(result, r#"<div class="game"><strong>{label}</strong>"#)?;
        for size in SIZES {
            write!(
                result,
                "<span>{}<small>{size}</small></span>",
                c.draw(Set::Tabler, new, size)?
            )?;
        }
        result.push_str("</div>");
    }
    Ok(result)
}

fn titles(label: &str) -> String {
    let context_class = if label.is_empty() { "" } else { " context" };
    let columns = ["Material", "Tabler"].map(|name|format!(r#"<div class="half"><div class="sizes"><span>16</span><span>20</span><span>24</span></div>{name}</div>"#)).join("");
    format!(r#"<div class="titles pair{context_class}">{label}{columns}</div>"#)
}

pub(super) fn write(dir: &Path) -> Result<()> {
    let c = Catalogue::load()?;
    let (icons, lookup_csv) = registers::register(&c)?;
    let (states, state_csv) = registers::contexts(&c, &c.states, "state")?;
    let (nav, nav_csv) = registers::contexts(&c, &c.navigation, "nav")?;
    let mut palette = String::new();
    crate::foundations::colours(&mut palette)?;
    let page = include_str!("comparison/page.html")
        .replace("{{tabler_version}}", crate::TABLER_VERSION)
        .replace(
            "{{fonts}}",
            &crate::style::FONTS.replace("../crates", "../../crates"),
        )
        .replace("{{palette}}", &palette)
        .replace("{{style}}", include_str!("comparison/style.css"))
        .replace(
            "{{samples}}",
            &(sample(&c, Set::Material)? + &sample(&c, Set::Tabler)?),
        )
        .replace("{{tools}}", &tools(&c)?)
        .replace("{{game}}", &game(&c)?)
        .replace("{{titles}}", &titles(""))
        .replace("{{context_titles}}", &titles("<div>Meaning</div>"))
        .replace("{{icons}}", &icons)
        .replace("{{states}}", &states)
        .replace("{{nav}}", &nav)
        .replace(
            "{{licence}}",
            &escape(include_str!("../../../egui/assets/LICENSE")),
        );
    fs::create_dir_all(dir)?;
    for (key, value) in [
        ("mapping", lookup_csv),
        ("states", state_csv),
        ("navigation", nav_csv),
    ] {
        fs::write(dir.join(format!("{key}.csv")), format!("\u{feff}{value}"))?;
    }
    fs::write(
        dir.join("gamepad-off.svg"),
        include_str!("../../../egui/assets/gamepad-off.svg"),
    )?;
    fs::write(dir.join("index.html"), page)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Catalogue, registers};

    #[test]
    fn compares_every_live_state_and_both_navigation_areas() -> crate::Result<()> {
        let c = Catalogue::load()?;
        assert_eq!(c.names.len(), 156);
        for (prefix, items, count, changes) in [
            ("state", &c.states, 195, 36),
            ("navigation", &c.navigation, 15, 11),
        ] {
            assert_eq!(items.len(), count);
            assert_eq!(
                items.iter().filter(|row| c.context_change(row)).count(),
                changes
            );
            let (_, csv) = registers::contexts(&c, items, prefix)?;
            assert_eq!(csv.lines().count(), count + 1);
            assert!(csv.contains("Tabler Outline 3.58.0"));
        }
        let (html, csv) = registers::register(&c)?;
        assert_eq!(csv.lines().count(), 157);
        assert!(csv.contains("Tabler Outline 3.58.0"));
        assert!(html.contains("gamepad-off.svg"));
        assert!(html.contains("eye-question"));
        Ok(())
    }
}
