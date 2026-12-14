// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contrast and clipping assertions for painted production controls.

use egui::{Color32, Shape};
use egui_kittest::Harness;
use tallyline_egui::Theme;

fn contrast(first: Color32, second: Color32) -> f32 {
    let luminance = |colour: Color32| {
        let [red, green, blue, _] = egui::Rgba::from(colour).to_array();
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let a = luminance(first);
    let b = luminance(second);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn text<T>(
    harness: &Harness<'_, T>,
    label: &str,
    background: Color32,
    theme: Theme,
) -> Result<(), String> {
    let minimum = if theme == Theme::HighContrast {
        7.0
    } else {
        4.5
    };
    let Some((text, clip)) = harness.output().shapes.iter().find_map(|shape| {
        if let Shape::Text(text) = &shape.shape
            && text.galley.job.text == label
        {
            Some((text, shape.clip_rect))
        } else {
            None
        }
    }) else {
        return Err(format!("Missing painted label {label}"));
    };
    let rect = text.galley.rect.translate(text.pos.to_vec2());
    assert!(
        clip.intersect(harness.ctx.content_rect())
            .contains_rect(rect),
        "{label} {rect:?} clipped by {clip:?}"
    );
    assert!(!text.galley.job.sections.is_empty());
    for section in &text.galley.job.sections {
        let colour =
            text.override_text_color
                .unwrap_or(if section.format.color == Color32::PLACEHOLDER {
                    text.fallback_color
                } else {
                    section.format.color
                });
        let ratio = contrast(colour, background);
        assert!(ratio >= minimum, "{label} {theme:?} text contrast {ratio}");
    }
    Ok(())
}

pub fn focus<T>(
    harness: &Harness<'_, T>,
    label: &str,
    bounds: egui::Rect,
    theme: Theme,
) -> Result<(), String> {
    let pixels = harness.ctx.pixels_per_point();
    let physical = |rect: egui::Rect| (rect.min * pixels, rect.max * pixels);
    let Some(frame) = harness.output().shapes.iter().find_map(|shape| {
        if let Shape::Rect(frame) = &shape.shape
            && physical(frame.rect) == physical(bounds)
            && frame.fill.a() == 255
        {
            assert!(
                shape
                    .clip_rect
                    .intersect(harness.ctx.content_rect())
                    .contains_rect(bounds.union(frame.rect)),
                "{label} {bounds:?} clipped by {:?}",
                shape.clip_rect
            );
            Some(frame)
        } else {
            None
        }
    }) else {
        return Err(format!("Missing focused button {label}"));
    };
    let visuals = &harness.ctx.global_style().visuals;
    assert_eq!(frame.stroke, visuals.widgets.active.bg_stroke);
    assert!(contrast(frame.stroke.color, visuals.panel_fill) >= 3.0);
    self::text(harness, label, frame.fill, theme)
}
