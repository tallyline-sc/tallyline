// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! WCAG relative luminance and contrast of the actual desktop palette.

use super::palette::{PALETTES, Palette, Result};
use egui::Color32;
use serde::Deserialize;
use std::collections::BTreeSet;
use tallyline_egui::Theme;

#[derive(Deserialize)]
struct Matrix {
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
struct Pair {
    theme: String,
    foreground: String,
    ground: String,
    required: f64,
    over: Option<[u8; 3]>,
}

fn luminance(rgb: [u8; 3]) -> f64 {
    let [red, green, blue] = rgb.map(|channel| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn verify(
    theme: Palette,
    foreground: &str,
    ground: &str,
    floor: f64,
    over: Option<[u8; 3]>,
) -> Result<()> {
    let colour = |name| {
        theme
            .colours
            .color(name)
            .ok_or_else(|| format!("Unknown colour {name}"))
    };
    let fg = colour(foreground)?;
    let bg = colour(ground)?;
    assert!(fg.is_opaque() && (bg.is_opaque() || over.is_some()));
    let rgb = if let Some([r, g, b]) = over {
        Color32::from_rgb(r, g, b).blend(bg)
    } else {
        bg
    };
    let a = luminance([fg.r(), fg.g(), fg.b()]);
    let b = luminance([rgb.r(), rgb.g(), rgb.b()]);
    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
    assert!(
        ratio >= floor,
        "{} {foreground} on {ground}: {ratio} < {floor}",
        theme.id
    );
    Ok(())
}

fn text_floor(theme: Palette) -> f64 {
    match theme.pairings {
        Theme::Dark | Theme::Light => 4.5,
        Theme::HighContrast => 7.0,
    }
}

#[test]
fn declared_pairs_meet_their_floors_without_rounding() -> Result<()> {
    let matrix: Matrix =
        serde_json::from_str(include_str!("../../../../ui/design-tokens/pairings.json"))?;
    let mut total = 0;
    for theme in PALETTES {
        let id = theme.id;
        let source = match theme.pairings {
            Theme::HighContrast => "high-contrast",
            Theme::Light | Theme::Dark => id,
        };
        let mut keys = BTreeSet::new();
        let mut text_pairs = 0;
        for pair in matrix.pairs.iter().filter(|pair| pair.theme == source) {
            let key = (&pair.foreground, &pair.ground, pair.over);
            assert!(keys.insert(key), "Duplicate pair in {id}: {key:?}");
            if pair.required != 3.0 {
                assert_eq!(pair.required, text_floor(theme), "{id}: {key:?}");
                text_pairs += 1;
            }
            verify(
                theme,
                &pair.foreground,
                &pair.ground,
                pair.required,
                pair.over,
            )?;
        }
        let count = if theme.pairings == Theme::HighContrast {
            201
        } else {
            196
        };
        assert_eq!(keys.len(), count, "Pair inventory in {id}");
        assert_eq!(text_pairs, 100, "Text pair inventory in {id}");
        if id == source {
            total += keys.len();
        }
    }
    assert_eq!(total, matrix.pairs.len(), "Unrecognised pairing theme");
    Ok(())
}

const SURFACES: [&str; 5] = [
    "surface-0",
    "surface-1",
    "surface-2",
    "surface-3",
    "surface-sunken",
];

#[test]
fn light_high_contrast_keeps_dark_text_on_light_surfaces() -> Result<()> {
    use tallyline_egui::tokens;
    let palette = &tokens::LIGHT_HIGH_CONTRAST;
    let lightness = |name| -> Result<f64> {
        let colour = palette
            .color(name)
            .ok_or("Missing light high-contrast role")?;
        Ok(luminance([colour.r(), colour.g(), colour.b()]))
    };
    for surface in SURFACES {
        assert!(
            lightness(surface)? > lightness("text-primary")?,
            "Reversed contrast on {surface}"
        );
    }
    Ok(())
}

#[test]
fn dark_surfaces_stay_in_the_luminance_band() -> Result<()> {
    let palette = Theme::Dark.palette();
    for name in SURFACES {
        let colour = palette.color(name).ok_or("Missing dark surface")?;
        assert!(
            luminance([colour.r(), colour.g(), colour.b()]) <= 0.04,
            "{name} exceeds the dark surface luminance limit"
        );
    }
    Ok(())
}

#[test]
fn review_marks_and_text_survive_their_actual_backgrounds() -> Result<()> {
    let row_grounds = ["surface-sunken", "selection-row-bg", "row-hover-bg"];
    let deviations = ["deviation-minor", "deviation-major", "no-reference"];
    for theme in PALETTES {
        for ground in SURFACES.into_iter().chain([
            "selection-row-bg",
            "row-hover-bg",
            "deviation-minor-bg",
            "deviation-major-bg",
            "no-reference-bg",
            "accent-subtle-bg",
        ]) {
            for text in ["text-primary", "text-secondary", "text-muted"] {
                verify(theme, text, ground, text_floor(theme), None)?;
            }
            verify(theme, "focus-ring", ground, 3.0, None)?;
        }
        for ground in row_grounds {
            for kind in deviations {
                verify(theme, &format!("{kind}-border"), ground, 3.0, None)?;
            }
            verify(theme, "border-strong", ground, 3.0, None)?;
        }
        for ground in ["surface-sunken", "row-hover-bg"] {
            verify(theme, "row-hover-mark", ground, 3.0, None)?;
        }
        for kind in deviations {
            verify(
                theme,
                &format!("{kind}-border"),
                &format!("{kind}-bg"),
                3.0,
                None,
            )?;
        }
        verify(
            theme,
            "deviation-major-badge-bg",
            "deviation-major-bg",
            3.0,
            None,
        )?;
        verify(
            theme,
            "reference-outdated-fg",
            "deviation-major-bg",
            text_floor(theme),
            None,
        )?;
    }
    Ok(())
}

#[test]
fn selection_controls_and_status_labels_meet_their_floors() -> Result<()> {
    for theme in PALETTES {
        let floor = text_floor(theme);
        verify(theme, "text-primary", "selection-text-bg", floor, None)?;
        verify(theme, "focus-ring-on-fill", "accent-pressed", 3.0, None)?;
        for ground in SURFACES
            .into_iter()
            .chain(["accent-subtle-bg", "selection-row-bg"])
        {
            verify(theme, "selection-row-mark", ground, 3.0, None)?;
            verify(theme, "text-link", ground, floor, None)?;
        }
        for family in [
            "neutral",
            "info",
            "success",
            "caution",
            "critical",
            "env-test",
            "env-production",
        ] {
            let background = format!("{family}-bg");
            let border = format!("{family}-border");
            verify(theme, &format!("{family}-fg"), &background, floor, None)?;
            verify(theme, &border, &background, 3.0, None)?;
            verify(theme, "focus-ring", &background, 3.0, None)?;
        }
    }
    Ok(())
}
