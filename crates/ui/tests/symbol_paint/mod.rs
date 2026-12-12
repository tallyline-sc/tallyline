// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Locates a complete Tabler outline in a rendered view by its translated path geometry.

use egui::epaint::{ColorMode, PathShape};
use egui::{Color32, Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};
use tallyline_egui::symbols::Symbol;

const SIZE: f32 = 20.0;
const POINT_TOLERANCE: f32 = 0.01;

fn paths(output: &FullOutput) -> Vec<&PathShape> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| {
            if let Shape::Path(path) = &clipped.shape {
                Some(path)
            } else {
                None
            }
        })
        .collect()
}

/// Returns the painted 20-point symbol cell and its foreground colour.
pub fn find(output: &FullOutput, symbol: Symbol) -> Option<(Rect, Color32)> {
    let cell = Rect::from_min_size(Pos2::ZERO, Vec2::splat(SIZE));
    let mut reference = Context::default().run_ui(RawInput::default(), |ui| {
        symbol.paint(ui.painter(), cell, Color32::WHITE);
    });
    reference.textures_delta.clear();
    let expected = paths(&reference);
    let origin = expected.first()?.points.first()?;
    paths(output).windows(expected.len()).find_map(|candidate| {
        let first = candidate.first()?;
        let offset = *first.points.first()? - *origin;
        let ColorMode::Solid(colour) = first.stroke.color else {
            return None;
        };
        let matches = candidate.iter().zip(&expected).all(|(actual, template)| {
            actual.closed == template.closed
                && actual.stroke.width == template.stroke.width
                && actual.stroke.color == ColorMode::Solid(colour)
                && actual.points.len() == template.points.len()
                && actual
                    .points
                    .iter()
                    .zip(&template.points)
                    .all(|(point, reference)| point.distance(*reference + offset) < POINT_TOLERANCE)
        });
        matches.then_some((cell.translate(offset), colour))
    })
}
