// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Examples, state-language index and keyboard walkthrough.

use super::{escape, icon};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use tallyline_egui::symbols;

pub(super) fn icons() -> super::Result<String> {
    let mut html = String::from(
        r#"<p><a href="tabler/index.html">Compare with Material Symbols</a> · <a href="../crates/egui/assets/LICENSE">Tabler MIT licence</a></p><div class="icons">"#,
    );
    for &(name, glyph) in symbols::ALL {
        glyph
            .svg_paths()
            .ok_or_else(|| format!("Missing drawing {name}"))?;
        let sizes = [16, 20, 24]
            .map(|size| super::sized_icon(glyph, size))
            .join("");
        write!(html, "<div><div>{sizes}</div><code>{name}</code></div>")?;
    }
    html.push_str("</div>");
    Ok(html)
}

#[derive(Deserialize)]
pub(super) struct Dictionary {
    pub(super) states: Vec<State>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) struct State {
    pub(super) group: String,
    pub(super) id: String,
    pub(super) icon: String,
    pub(super) label: String,
    tokens: String,
    accessible_text: String,
    notes: Option<String>,
    rules: Option<String>,
    #[serde(default)]
    pub(super) deprecated: bool,
}

pub(super) fn states() -> super::Result<String> {
    let source: Dictionary =
        serde_json::from_str(include_str!("../../../../ui/design-tokens/states.json"))?;
    let glyphs: BTreeMap<_, _> = symbols::ALL.iter().copied().collect();
    let mut groups = BTreeMap::new();
    for state in &source.states {
        let title = if state.deprecated {
            "Retired"
        } else {
            state
                .group
                .rsplit(" / ")
                .next()
                .unwrap_or(&state.group)
                .split(" (")
                .next()
                .unwrap_or(&state.group)
        };
        groups.entry(title).or_insert_with(Vec::new).push(state);
    }
    let mut html = String::new();
    for (name, entries) in groups {
        write!(
            html,
            r#"<details><summary>{} <span>({})</span></summary>"#,
            escape(name),
            entries.len()
        )?;
        for entry in entries {
            let symbol = match entry.icon.trim_matches('`') {
                "none" | "none in cells" => String::new(),
                key => super::sized_icon(
                    *glyphs
                        .get(key)
                        .ok_or_else(|| format!("Missing glyph {key}"))?,
                    16,
                ),
            };
            let tokens = entry.tokens.replace('`', "");
            let first = tokens
                .split_whitespace()
                .next()
                .ok_or("Missing state tokens")?
                .trim_end_matches(',')
                .replace('*', "fg");
            let cue = match first.as_str() {
                "deviation-major-bg" => "deviation-major-fg",
                "deviation-minor-bg" => "deviation-minor-fg",
                "no-reference-bg" => "no-reference-fg",
                "success-bg-strong" => "success-fg",
                "critical-bg-strong" => "critical-fg",
                _ => &first,
            };
            write!(
                html,
                r#"<article class="entry"><div><strong style="--cue:var(--{})">{} {}</strong><code>{}</code></div><div>"#,
                escape(cue),
                symbol,
                escape(&entry.label),
                escape(&entry.id)
            )?;
            for text in [&entry.rules, &entry.notes].into_iter().flatten() {
                write!(html, "<p>{}</p>", escape(text))?;
            }
            if entry.accessible_text != "same as label" {
                write!(
                    html,
                    "<p>Accessible wording · {}</p>",
                    escape(&entry.accessible_text)
                )?;
            }
            write!(html, "<code>{}</code></div></article>", escape(&tokens))?;
        }
        html.push_str("</details>");
    }
    Ok(html)
}

fn language_sample(html: &mut String) -> super::Result<()> {
    use tallyline_ui::api::Catalogue;
    let english = Catalogue::english()?;
    let german = Catalogue::german()?;
    write!(
        html,
        r#"<div class="language-sample">
        <h3>Welcome message</h3>
        <fieldset class="switch"><legend class="sr">Interface language</legend>
        <label><input type="radio" name="language" id="lang-en" checked>{}</label>
        <label lang="de-DE"><input type="radio" name="language" id="lang-de">{}</label>
        </fieldset><div aria-live="polite">"#,
        escape(english.text("settings.language_english")),
        escape(german.text("settings.language_german"))
    )?;
    for (tag, catalogue) in [("en-GB", english), ("de-DE", german)] {
        write!(
            html,
            r#"<div lang="{tag}"><strong>{}</strong><p>{}</p></div>"#,
            escape(catalogue.text("onboarding.title")),
            escape(catalogue.text("onboarding.introduction"))
        )?;
    }
    html.push_str("</div></div>");
    Ok(())
}

pub(super) fn controls(css: &mut String) -> super::Result<String> {
    let mut html = String::from(
        r#"<div class="box scale">
        <h2>Text and controls</h2>
        <p>Preview a size below. In the desktop app, Settings remembers your choice on restart.</p>
        <fieldset class="switch"><legend class="sr">Preview size</legend>"#,
    );
    for scale in tallyline_workflows::api::model::UiScale::ALL {
        let percent = scale.percent();
        let checked = if scale == Default::default() {
            "checked"
        } else {
            ""
        };
        write!(
            html,
            r#"<label><input type="radio" name="size" id="size-{percent}" {checked}>{percent}%</label>"#
        )?;
        write!(
            css,
            ".scale:has(#size-{percent}:checked){{--sample-size:{percent}%}}"
        )?;
    }
    html.push_str(
        r#"</fieldset><div class="sample">
        <strong>Carbon-Silk</strong>
        <b>1,315 aUEC / SCU</b>
        <label><input type="checkbox">Include stock</label></div>"#,
    );
    language_sample(&mut html)?;
    html.push_str(
        r#"</div><div class="box below">
    <h2>Manual entry</h2><p>Enter an observed value. The UEX reference stays separate.</p>
    <div class="form-wrap"><form method="dialog"><label for="price">Price per SCU · aUEC</label>
    <input id="price" type="text" inputmode="decimal" autocomplete="off" aria-describedby="prior">
    <small id="prior">UEX 1,042 · 3 days ago</small>
    <fieldset class="switch"><legend>Trade side</legend>
    <label><input type="radio" name="side" checked>Buy</label>
    <label><input type="radio" name="side">Sell</label></fieldset>
    <label><input type="checkbox">Include the observed stock</label>
    <button type="reset">Reset example</button></form></div></div>
    <h2 class="below">Feedback</h2>"#,
    );
    for (role, glyph, label, detail) in [
        (
            "neutral",
            symbols::FILE_PENCIL,
            "Draft",
            "Saved on this device.",
        ),
        (
            "info",
            symbols::CLOUD_OFF,
            "Offline",
            "Review can continue. Sending waits for a connection.",
        ),
        (
            "success",
            symbols::CIRCLE_CHECK,
            "Confirmed",
            "This price has been checked.",
        ),
        (
            "caution",
            symbols::HISTORY,
            "Reference outdated",
            "Check the age before comparing values.",
        ),
        (
            "critical",
            symbols::ALERT_CIRCLE,
            "Release blocked",
            "Choose a terminal to continue.",
        ),
    ] {
        write!(
            html,
            r#"<div class="message" style="--ink:var(--{role}-fg);--fill:var(--{role}-bg);--line:var(--{role}-border)"><strong>{} {label}</strong> {detail}</div>"#,
            icon(glyph)
        )?;
    }
    Ok(html)
}

pub(super) const CHECKS: &str = r##"
<div class="box"><h2>Try a review without a mouse</h2>
<ol><li>Open <a href="#overview">Overview</a> and tab to the commodity list.</li>
<li>Use the arrow keys to select Carbon-Silk. The coloured badge and its label describe the change.</li>
<li>Tab to confirmation. Press Space, check the message and press Space again to undo.</li>
<li>Repeat in high contrast and at 200% browser zoom. Check every focused control is visible.</li></ol></div>
<h2 class="below">Design targets</h2>
<p>Text ≥ 4.5:1, raised to 7:1 in high contrast. Meaningful lines, icons and focus indicators ≥ 3:1. Keep targets at least 24 × 24.</p>
<p>In the desktop review, F8 and Shift + F8 move between required decisions. Selecting a field never approves it. Background events leave focus alone.</p>
<p>This offline specimen illustrates the design. Native rendering, keyboard paths and operating-system scaling need separate checks.</p>
<p><a href="../docs/design-system/accessibility-report.md">Read the accessibility report</a> · <a href="../docs/design-system/review.md">Read the design review</a></p>"##;
