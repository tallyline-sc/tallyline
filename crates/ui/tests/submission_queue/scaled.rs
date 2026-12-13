// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paint and keyboard checks at the minimum queue viewport.

use egui::{Color32, Shape};
use egui_kittest::Harness;
use tallyline_egui::{Density, Motion, Theme};
use tallyline_ui::api::model::{QueueCommand, SubmissionQueue};
use tallyline_ui::api::{self, Catalogue};

type QueueHarness = Harness<'static, (SubmissionQueue, Vec<QueueCommand>)>;

pub(super) fn draw(
    state: SubmissionQueue,
    catalogue: Catalogue,
    theme: Theme,
    zoom: f32,
) -> std::io::Result<QueueHarness> {
    let mut fonts = Some(super::font_files()?);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 640.0))
        .build_ui_state(
            move |ui, state: &mut (SubmissionQueue, Vec<QueueCommand>)| {
                if let Some(fonts) = fonts.take() {
                    api::configure_fonts(ui.ctx(), fonts);
                    tallyline_egui::apply_theme(
                        ui.ctx(),
                        theme,
                        Density::Comfortable,
                        Motion::Reduced,
                    );
                    ui.ctx().set_zoom_factor(zoom);
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(command) =
                        api::show_submission_queue(ui, &mut state.0, &catalogue, theme)
                    {
                        state.1.push(command);
                    }
                });
            },
            (state, Vec::new()),
        );
    harness.run();
    assert!((harness.ctx.zoom_factor() - zoom).abs() < f32::EPSILON);
    Ok(harness)
}

fn contrast(first: Color32, second: Color32) -> f32 {
    let luminance = |colour: Color32| {
        let [red, green, blue, _] = egui::Rgba::from(colour).to_array();
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let a = luminance(first);
    let b = luminance(second);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(super) fn text(
    harness: &QueueHarness,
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

pub(super) fn focus(
    harness: &QueueHarness,
    label: &str,
    bounds: egui::Rect,
    theme: Theme,
) -> Result<(), String> {
    let Some(frame) = harness.output().shapes.iter().find_map(|shape| {
        if let Shape::Rect(frame) = &shape.shape
            && frame.rect == bounds
            && frame.fill.a() == 255
        {
            assert!(
                shape
                    .clip_rect
                    .intersect(harness.ctx.content_rect())
                    .contains_rect(bounds),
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
