// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! State artwork at the supported display scales and themes.

use egui::epaint::ColorMode;
use egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};
use tallyline_egui::{Density, Icon, Motion, Theme};

#[test]
fn state_icons_use_the_approved_tabler_meanings() {
    for (icon, name) in [
        (Icon::ConfirmReading, "eye-question"),
        (Icon::SelectReading, "arrow-fork"),
        (Icon::CorrectValue, "edit"),
        (Icon::UserEntered, "pencil"),
        (Icon::Confirmed, "circle-check"),
        (Icon::DoubleConfirmed, "checks"),
        (Icon::Unreviewed, "circle"),
        (Icon::MinorDeviation, "arrows-right-left"),
        (Icon::MajorDeviation, "alert-octagon"),
        (Icon::NoReference, "database-question"),
        (Icon::OutdatedReference, "history"),
    ] {
        assert_eq!(icon.symbol().name(), name);
    }
}

#[test]
fn state_paths_fit_their_cells_and_inherit_the_theme_without_an_icon_font() {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        let colour = theme.palette().color("text-primary").expect("foreground");
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let context = Context::default();
            context.set_pixels_per_point(scale);
            tallyline_egui::apply_theme(&context, theme, Density::Comfortable, Motion::Reduced);
            for size in [16.0, 20.0, 24.0] {
                let cell = Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::splat(size));
                for icon in Icon::STATE_ICONS {
                    let mut output = context.run_ui(RawInput::default(), |ui| {
                        icon.paint(ui.painter(), cell, ui.visuals().text_color());
                    });
                    output.textures_delta.clear();
                    let mut bounds = Rect::NOTHING;
                    for clipped in &output.shapes {
                        let shape = &clipped.shape;
                        assert!(!matches!(shape, Shape::Text(_)));
                        if let Shape::Path(path) = shape {
                            assert_eq!(path.stroke.color, ColorMode::Solid(colour));
                            bounds = bounds.union(shape.visual_bounding_rect());
                        }
                    }
                    assert!(
                        bounds.is_positive() && cell.contains_rect(bounds),
                        "{icon:?} at {size} pt and {scale}× in {theme:?} occupies {bounds:?}"
                    );
                }
            }
        }
    }
}
