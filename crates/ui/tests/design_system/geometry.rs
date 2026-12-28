// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop control sizes, visible focus geometry and reduced motion.

use super::palette::Result;
use egui::Context;
use serde_json::Value;
use tallyline_egui::{Density, Motion, Theme};

fn pixels(base: &Value, group: &str, name: &str) -> Result<u16> {
    let path = format!("/{group}/{group}-{name}/$value");
    let dimension = base
        .pointer(&path)
        .ok_or_else(|| format!("Missing {path}"))?;
    assert_eq!(dimension.get("unit").and_then(Value::as_str), Some("px"));
    let value = dimension
        .get("value")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("Invalid {path}"))?;
    Ok(u16::try_from(value)?)
}

#[test]
fn minimum_window_and_control_sizes_agree_with_the_desktop() -> Result<()> {
    let base: Value = serde_json::from_str(include_str!(
        "../../../../ui/design-tokens/base.tokens.json"
    ))?;
    let size = |name| pixels(&base, "size", name);
    assert_eq!(size("window-min-width")?, 800);
    assert_eq!(size("window-min-height")?, 640);
    assert_eq!(size("row-compact")?, 28);
    assert_eq!(size("row-comfortable")?, 36);
    assert_eq!(size("icon-sm")?, 16);
    assert_eq!(size("icon-md")?, 20);
    assert_eq!(size("icon-lg")?, 24);
    assert_eq!(
        base.pointer("/width/width-icon/$value/value")
            .and_then(Value::as_f64),
        Some(f64::from(tallyline_egui::symbols::STROKE))
    );
    let minimum = size("in-cell-control")?;
    assert!(minimum >= 24 && minimum <= size("row-compact")?);
    assert!(size("control-small")? >= 24);
    let control = size("control")?;
    assert!(control >= size("control-small")?);
    let focus = pixels(&base, "width", "focus-ring")?;
    assert!(focus >= 2 && pixels(&base, "width", "focus-gap")? >= 1);
    assert_eq!(pixels(&base, "width", "selection-mark")?, 4);

    let context = Context::default();
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        for density in [Density::Compact, Density::Comfortable] {
            tallyline_egui::apply_theme(&context, theme, density, Motion::Reduced);
            let style = context.global_style();
            let target = style.spacing.interact_size;
            assert!(target.x >= f32::from(control) && target.y >= f32::from(control));
            let stroke = style.visuals.widgets.active.bg_stroke;
            assert!(stroke.width >= f32::from(focus));
            assert_eq!(Some(stroke.color), theme.palette().color("focus-ring"));
            assert_eq!(style.animation_time, 0.0);
            assert!(!style.visuals.image_loading_spinners);
        }
    }
    Ok(())
}
