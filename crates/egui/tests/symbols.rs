// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Identity and native paint checks for the embedded symbol catalogue.

use egui::epaint::Shape;
use egui::{Color32, RawInput, Rect};
use std::collections::BTreeSet;
use tallyline_egui::{Density, Motion, Theme, symbols};

#[test]
fn the_catalogue_and_sprite_cover_each_other_exactly() {
    let source = include_str!("../assets/tabler.svg");
    let mut names = BTreeSet::new();
    let mut drawings = BTreeSet::new();
    for &(name, symbol) in symbols::ALL {
        assert_eq!(name, symbol.name());
        assert!(names.insert(name), "{name}");
        let paths = symbol.svg_paths().unwrap();
        assert!(paths.starts_with("<path d=\"M"), "{name}");
        assert!(drawings.insert(paths), "Duplicate artwork for {name}");
    }
    assert_eq!(names.len(), 198);
    assert!(names.remove("gamepad-off"));
    let sprite = source.lines().filter_map(|line| {
        line.strip_prefix("<symbol id=\"")?
            .split_once('"')
            .map(|(id, _)| id)
    });
    assert!(names.into_iter().eq(sprite));
}

#[test]
fn every_outline_paints_at_all_sizes_and_scales_in_the_text_colour() {
    let ctx = egui::Context::default();
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        tallyline_egui::apply_theme(&ctx, theme, Density::Comfortable, Motion::Reduced);
        let ink = theme.palette().color("text-primary").unwrap();
        for scale in [0.8, 1.0, 1.25, 1.5, 1.75, 2.0] {
            ctx.set_pixels_per_point(scale);
            for size in [16.0, 20.0, 24.0] {
                let mut output = ctx.run_ui(RawInput::default(), |ui| {
                    for (n, &(_, symbol)) in symbols::ALL.iter().enumerate() {
                        let origin = egui::pos2((n % 15) as f32 * 32.0, (n / 15) as f32 * 32.0);
                        let rect = Rect::from_min_size(origin, egui::Vec2::splat(size));
                        symbol.paint(ui.painter(), rect, ink);
                    }
                });
                output.textures_delta.clear();
                let mut occupied = BTreeSet::new();
                for clipped in &output.shapes {
                    let points = if let Shape::Path(path) = &clipped.shape {
                        assert_eq!(path.stroke.width, symbols::STROKE);
                        assert_eq!(path.stroke.color, egui::epaint::ColorMode::Solid(ink));
                        assert_eq!(path.fill, Color32::TRANSPARENT);
                        path.points.as_slice()
                    } else if let Shape::Circle(dot) = &clipped.shape {
                        assert_eq!(dot.fill, ink);
                        assert_eq!(dot.radius, symbols::STROKE / 2.0);
                        std::slice::from_ref(&dot.center)
                    } else {
                        continue;
                    };
                    let first = points.first().unwrap();
                    let cell = (
                        (first.x / 32.0).floor() as i32,
                        (first.y / 32.0).floor() as i32,
                    );
                    let min = egui::pos2(cell.0 as f32 * 32.0, cell.1 as f32 * 32.0);
                    let bounds = Rect::from_min_size(min, egui::Vec2::splat(size)).expand(0.01);
                    assert!(points.iter().all(|p| bounds.contains(*p)), "{cell:?}");
                    occupied.insert(cell);
                }
                assert_eq!(
                    occupied.len(),
                    symbols::ALL.len(),
                    "{theme:?} at {size} × {scale}"
                );
            }
        }
    }
}
