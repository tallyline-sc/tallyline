// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paint and keyboard checks at the minimum queue viewport.

#[path = "../resources/paint.rs"]
mod paint;

use egui_kittest::Harness;
pub(super) use paint::{focus, text};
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
