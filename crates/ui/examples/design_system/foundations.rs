// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renders colour, type and dimension specimens from the source documents.

use serde_json::Value;
use std::fmt::Write as _;
use tallyline_egui::TypeStyle;
use tallyline_egui::tokens::{self, ThemeColors};

const THEMES: [(&str, &ThemeColors); 4] = [
    ("dark", &tokens::DARK),
    ("light", &tokens::LIGHT),
    ("high-contrast", &tokens::HIGH_CONTRAST),
    ("light-high-contrast", &tokens::LIGHT_HIGH_CONTRAST),
];

pub(super) fn colours(css: &mut String) -> super::Result<String> {
    let sources: [Value; THEMES.len()] = [
        serde_json::from_str(include_str!(
            "../../../../ui/design-tokens/theme-dark.tokens.json"
        ))?,
        serde_json::from_str(include_str!(
            "../../../../ui/design-tokens/theme-light.tokens.json"
        ))?,
        serde_json::from_str(include_str!(
            "../../../../ui/design-tokens/theme-high-contrast.tokens.json"
        ))?,
        serde_json::from_str(include_str!(
            "../../../../ui/design-tokens/theme-light-high-contrast.tokens.json"
        ))?,
    ];
    let colours = sources
        .first()
        .ok_or("Missing theme")?
        .get("color")
        .and_then(Value::as_object)
        .ok_or("Missing colours")?;
    let mut groups = [
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];
    let mut palettes = THEMES.map(|_| String::new());
    for ((selected, _), palette) in THEMES.into_iter().zip(&mut palettes) {
        for (key, _) in THEMES {
            let display = if selected == key { "block" } else { "none" };
            write!(palette, "--hex-{key}:{display};")?;
        }
        write!(css, ".hex.{selected}{{display:var(--hex-{selected})}}")?;
    }
    for (name, token) in colours.iter().filter(|(name, _)| !name.starts_with('$')) {
        let mut values = String::new();
        for ((key, theme), palette) in THEMES.into_iter().zip(&mut palettes) {
            let colour = theme
                .color(name)
                .ok_or_else(|| format!("Unknown colour {name}"))?;
            let [r, g, b, a] = colour.to_srgba_unmultiplied();
            let mut hex = format!("#{r:02X}{g:02X}{b:02X}");
            if a != 255 {
                write!(hex, "{a:02X}")?;
            }
            write!(palette, "--{name}:{hex};")?;
            write!(values, r#"<code class="hex {key}">{hex}</code>"#)?;
        }
        let group = match name.split('-').next() {
            Some("surface" | "border" | "scrim" | "overlay" | "redaction") => 0,
            Some("text" | "selection" | "row" | "focus" | "accent") => 1,
            Some("success" | "info" | "neutral" | "caution" | "critical" | "env") => 2,
            _ => 3,
        };
        let group = if token
            .get("$description")
            .and_then(Value::as_str)
            .is_some_and(|s| s.starts_with("Primitive"))
        {
            4
        } else {
            group
        };
        write!(
            groups.get_mut(group).ok_or("Invalid colour group")?,
            r#"<div class="colour"><div style="background:var(--{name})"></div><strong>{name}</strong>{values}</div>"#
        )?;
    }
    for (source, palette) in sources.iter().zip(&mut palettes) {
        shadows(source, palette)?;
    }
    let [dark, light, contrast, light_contrast] = palettes;
    write!(
        css,
        r#":root{{{dark}color-scheme:dark}}
    @media(prefers-color-scheme:light){{:root:has(#system:checked){{{light}color-scheme:light}}}}
    @media(prefers-contrast:more){{:root:has(#system:checked){{{contrast}color-scheme:dark}}}}
    @media(prefers-contrast:more) and (prefers-color-scheme:light){{:root:has(#system:checked){{{light_contrast}color-scheme:light}}}}
    :root:has(#light:checked){{{light}color-scheme:light}}
    :root:has(#high-contrast:checked){{{contrast}color-scheme:dark}}
    :root:has(#light-high-contrast:checked){{{light_contrast}color-scheme:light}}"#
    )?;
    let mut html = String::new();
    for (title, items) in [
        "Surfaces &amp; borders",
        "Text &amp; interaction",
        "Feedback &amp; modes",
        "Review",
        "Base colours",
    ]
    .into_iter()
    .zip(groups)
    {
        write!(
            html,
            r#"<h2 class="below">{title}</h2><div class="palette">{items}</div>"#
        )?;
    }
    Ok(html)
}

fn shadows(source: &Value, palette: &mut String) -> super::Result<()> {
    let tokens = source
        .get("shadow")
        .and_then(Value::as_object)
        .ok_or("Missing shadows")?;
    for (name, entry) in tokens.iter().filter(|(name, _)| !name.starts_with('$')) {
        let value = entry.get("$value").ok_or("Missing shadow")?;
        let number = |path| {
            value
                .pointer(path)
                .and_then(Value::as_f64)
                .ok_or("Missing shadow value")
        };
        let colour = value
            .pointer("/color/hex")
            .and_then(Value::as_str)
            .ok_or("Missing shadow colour")?;
        let alpha = number("/color/alpha")? * 100.0;
        if alpha == 0.0 {
            write!(palette, "--{name}:none;")?;
        } else {
            let y = number("/offsetY/value")?;
            let blur = number("/blur/value")?;
            let x = number("/offsetX/value")?;
            write!(
                palette,
                "--{name}:{x}px {y}px {blur}px color-mix(in srgb,{colour} {alpha}%,transparent);"
            )?;
        }
    }
    Ok(())
}

pub(super) struct Base(Value);

impl Base {
    pub(super) fn read() -> super::Result<Self> {
        Ok(Self(serde_json::from_str(include_str!(
            "../../../../ui/design-tokens/base.tokens.json"
        ))?))
    }

    pub(super) fn typography(&self, css: &mut String) -> super::Result<String> {
        let mut html = String::new();
        for style in TypeStyle::ALL {
            let name = style.name();
            let path = format!("/typography/{name}");
            let entry = self.0.pointer(&path).ok_or("Missing style")?;
            let size = style.font_id().size;
            let height = entry
                .pointer("/$extensions/tallyline/lineHeightPx")
                .and_then(Value::as_f64)
                .ok_or("Missing line height")?;
            let weight = entry
                .pointer("/$value/fontWeight")
                .and_then(Value::as_u64)
                .ok_or("Missing weight")?;
            let mono = entry.pointer("/$value/fontFamily").and_then(Value::as_str)
                == Some("{font-family.mono}");
            let face = if mono { "var(--mono)" } else { "var(--sans)" };
            let sample = match name {
                "display-name" => "Tallyline",
                "keycap" => "Shift + F8",
                "button" => "Review price",
                "chip" => "Ready",
                "label-caps" => "COMMODITY",
                _ if mono => "1,315.00   +26.2%",
                _ => "Trade and Development Division",
            };
            write!(
                css,
                ".type-{name}{{font:{weight} {rem}rem/{line} {face}}}",
                rem = size / 16.0,
                line = height / f64::from(size)
            )?;
            write!(
                html,
                r#"<div class="specimen"><div><strong>{name}</strong><br><code>{size}/{height} px · {weight}</code></div><div class="type-{name}">{sample}</div></div>"#
            )?;
        }
        Ok(html)
    }

    pub(super) fn measures(&self, css: &mut String) -> super::Result<String> {
        let mut html = String::from(
            "<p>At 800 × 640, allow wrapping and scrolling. Keep controls at least 24 × 24 even in compact rows.</p>",
        );
        css.push_str(":root{");
        for (family, title) in [
            ("spacing", "Spacing"),
            ("radius", "Corners"),
            ("width", "Lines"),
            ("size", "Sizes"),
        ] {
            let tokens = self
                .0
                .get(family)
                .and_then(Value::as_object)
                .ok_or("Missing dimensions")?;
            write!(html, r#"<h2 class="below">{title}</h2>"#)?;
            let mut dimensions = Vec::new();
            for (name, entry) in tokens {
                if name.starts_with('$') || entry.get("$deprecated").is_some() {
                    continue;
                }
                let value = entry
                    .pointer("/$value/value")
                    .and_then(Value::as_f64)
                    .ok_or("Missing dimension")?;
                dimensions.push((value, name));
            }
            dimensions.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            for (value, name) in dimensions {
                write!(css, "--{name}:{value}px;")?;
                let property = if family == "radius" {
                    "border-radius"
                } else {
                    "width"
                };
                write!(
                    html,
                    r#"<div class="measure"><span>{name}</span><code>{value} px</code><span class="{family}" style="{property}:var(--{name})"></span></div>"#
                )?;
            }
        }
        css.push('}');
        html.push_str(r#"<h2 class="below">Shadows</h2>
            <p>Use a glow for one focal panel at most, in Dark only. High contrast uses outlines alone.</p>
            <div class="previews elevation">
            <div class="box" style="box-shadow:var(--shadow-popover)">Popover</div>
            <div class="box" style="box-shadow:var(--shadow-dialog)">Dialog</div>
            <div class="box" style="box-shadow:var(--shadow-glow-focal)">Focal panel</div></div>"#);
        let duration = |name| {
            self.0
                .pointer(&format!("/motion/duration-{name}/$value/value"))
                .and_then(Value::as_u64)
                .ok_or("Missing duration")
        };
        write!(
            html,
            r#"<h2 class="below">Motion</h2><p>Hover and press · {} ms. Selection and opening panels · {} ms. Use ease-out. With reduced motion or the game running, change states immediately. This page uses no animation.</p>"#,
            duration("hover")?,
            duration("select")?
        )?;
        Ok(html)
    }
}
