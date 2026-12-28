// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes the offline design reference using the desktop palette and symbol catalogue.

mod catalogue;
mod comparison;
mod foundations;
mod review;
mod style;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use tallyline_egui::symbols;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const TABLER_VERSION: &str = "3.58.0";

fn tabler_label() -> String {
    format!("Tabler Outline {TABLER_VERSION}")
}

fn main() -> Result<()> {
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design-previews");
    let page = render()?;
    fs::create_dir_all(&output)?;
    fs::write(output.join("index.html"), page)?;
    comparison::write(&output.join("tabler"))?;
    Ok(())
}

fn render() -> Result<String> {
    let mut css = String::new();
    let mut html = String::new();
    let colours = foundations::colours(&mut css)?;
    let base = foundations::Base::read()?;
    let typography = base.typography(&mut css)?;
    let measures = base.measures(&mut css)?;
    review::show(&mut html, &mut css)?;
    section(
        &mut html,
        "colour",
        "Colour",
        "Choose colours by purpose. Change the theme to inspect each value.",
        &colours,
    )?;
    section(
        &mut html,
        "type",
        "Typography",
        "IBM Plex Sans for reading. JetBrains Mono NL for comparing prices, quantities and changes.",
        &typography,
    )?;
    section(
        &mut html,
        "layout",
        "Layout &amp; motion",
        "Comfortable rows are the default. Increase the row height when text needs more room.",
        &measures,
    )?;
    section(
        &mut html,
        "icons",
        "Icons",
        &format!(
            "{} · 197 symbols and a custom gamepad. Each group shows 16, 20 and 24 px. Pair each state icon with text.",
            tabler_label()
        ),
        &catalogue::icons()?,
    )?;
    section(
        &mut html,
        "controls",
        "Controls",
        "Try the fields with Tab, Space and the arrow keys. This example only changes the page.",
        &catalogue::controls(&mut css)?,
    )?;
    section(
        &mut html,
        "states",
        "State library",
        "Open a group to compare its labels, symbols and accessible wording. Some states describe planned features.",
        &catalogue::states()?,
    )?;
    section(
        &mut html,
        "checks",
        "Accessibility",
        "Use the same tasks in every theme. Colour is one of several cues.",
        catalogue::CHECKS,
    )?;
    let mut skip_links = String::new();
    let nav = navigation(&mut css, &mut skip_links)?;
    Ok(format!(
        r##"<!doctype html>
<html lang="en-GB"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Tallyline · Design system</title>
<link rel="icon" href="../branding/tallyline-avatar-dark.svg">
<style>{fonts}{css}{styles}</style></head>
<body>{skip_links}
<div class="shell">{nav}<div class="workspace">
<header><span>Design system</span>
<fieldset class="switch"><legend class="sr">Theme</legend>
<label><input type="radio" name="theme" id="system" checked>System</label>
<label><input type="radio" name="theme" id="dark">Dark</label>
<label><input type="radio" name="theme" id="light">Light</label>
<label><input type="radio" name="theme" id="high-contrast">Dark high contrast</label>
<label><input type="radio" name="theme" id="light-high-contrast">Light high contrast</label>
</fieldset></header>
<main>{html}</main>
</div></div></body></html>"##,
        fonts = style::FONTS,
        styles = style::CSS
    ))
}

fn navigation(css: &mut String, skip_links: &mut String) -> Result<String> {
    let mut nav = String::from(
        r#"<nav aria-label="Design system">
<div class="brand"><img src="../branding/tallyline-avatar-dark.svg" width="40" height="40" alt="">Tallyline</div>"#,
    );
    for (group, id, label, glyph) in [
        ("Explore", "overview", "Overview", symbols::LAYOUT_DASHBOARD),
        ("Foundations", "colour", "Colour", symbols::COLOR_SWATCH),
        ("", "type", "Typography", symbols::TYPOGRAPHY),
        ("", "layout", "Layout &amp; motion", symbols::LAYOUT),
        ("", "icons", "Icons", symbols::ICONS),
        (
            "Patterns",
            "controls",
            "Controls",
            symbols::ADJUSTMENTS_HORIZONTAL,
        ),
        ("", "states", "State library", symbols::LIBRARY),
        ("", "checks", "Accessibility", symbols::ACCESSIBLE),
    ] {
        if !group.is_empty() {
            write!(nav, "<strong class=eyebrow>{group}</strong>")?;
        }
        write!(
            nav,
            r##"<a class="nav-{id}" href="#{id}">{glyph}{label}</a>"##,
            glyph = icon(glyph)
        )?;
        write!(
            skip_links,
            r##"<a class="skip skip-{id}" href="#{id}">Skip to content</a>"##
        )?;
        let selector = if id == "overview" {
            "body:not(:has(section:target)),body:has(#overview:target)".to_owned()
        } else {
            format!("body:has(#{id}:target)")
        };
        write!(
            css,
            ":is({selector}) .skip-{id}{{display:block}}:is({selector}) .nav-{id}{{color:var(--text-primary);background:var(--accent-subtle-bg);border-inline-start-color:var(--selection-row-mark)}}"
        )?;
    }
    nav.push_str("</nav>");
    Ok(nav)
}

fn section(
    html: &mut String,
    id: &str,
    title: &str,
    intro: &str,
    content: &str,
) -> std::fmt::Result {
    write!(
        html,
        r#"<section id="{id}" tabindex="-1"><h1>{title}</h1><p class="intro">{intro}</p>{content}</section>"#
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn icon(symbol: symbols::Symbol) -> String {
    sized_icon(symbol, 20)
}

fn sized_icon(symbol: symbols::Symbol, size: u8) -> String {
    let stroke = 24.0 * symbols::STROKE / f32::from(size);
    let Some(paths) = symbol.svg_paths() else {
        return escape(symbol.name());
    };
    format!(
        r#"<svg aria-hidden="true" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{paths}</svg>"#
    )
}
