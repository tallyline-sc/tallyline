// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decodes the fixed set of path elements in the two embedded drawings.

use egui::{Color32, Painter, Pos2, Rect, Shape, Vec2};
use kurbo::{BezPath, PathEl};

/// Stroke width in logical pixels for all display sizes.
pub const STROKE: f32 = 1.5;

const SPRITE: &str = include_str!("../assets/tabler.svg");
const GAME_CLOSED: &str = include_str!("../assets/gamepad-off.svg");
const GRID: f32 = 24.0;
const FLATNESS: f64 = 0.04;

pub(crate) struct Outline {
    paths: &'static str,
    contours: Vec<Vec<Vec2>>,
}

impl Outline {
    pub(crate) fn load(name: &str) -> Option<Self> {
        let paths = elements(name)?;
        let mut contours = Vec::new();
        let mut rest = paths;
        while !rest.is_empty() {
            let (element, tail) = rest.strip_prefix("<path d=\"")?.split_once("/>")?;
            let (data, attributes) = element.split_once('"')?;
            if !matches!(attributes, "" | " fill=\"currentColor\"")
                || !data.starts_with('M')
                || !data.bytes().all(|c| b"0123456789.- ,Machlmqv".contains(&c))
            {
                return None;
            }
            let path = BezPath::from_svg(data).ok()?;
            kurbo::flatten(path, FLATNESS, |part| match part {
                PathEl::MoveTo(p) => contours.push(vec![offset(p)]),
                PathEl::LineTo(p) => {
                    if let Some(line) = contours.last_mut() {
                        line.push(offset(p));
                    }
                }
                PathEl::ClosePath | PathEl::QuadTo(..) | PathEl::CurveTo(..) => {
                    debug_assert!(false, "expected open flattened paths");
                }
            });
            rest = tail;
        }
        if contours.is_empty() || contours.iter().any(|line| line.len() < 2) {
            return None;
        }
        Some(Self { paths, contours })
    }

    pub(crate) fn paths(&self) -> &'static str {
        self.paths
    }

    pub(crate) fn paint(&self, painter: &Painter, rect: Rect, color: Color32) {
        let scale = rect.width().min(rect.height()) / GRID;
        let position = |point: &Vec2| rect.center() + *point * scale;
        let stroke = egui::Stroke::new(STROKE, color);
        for contour in &self.contours {
            let mut points: Vec<Pos2> = contour.iter().map(position).collect();
            if let [start, .., end] = points.as_slice() {
                let radius = STROKE / 2.0;
                if points.len() == 2 && start.distance(*end) < radius {
                    painter.circle_filled(start.lerp(*end, 0.5), radius, color);
                    continue;
                }
                if points.len() > 3 && start.distance(*end) < f32::EPSILON {
                    points.pop();
                    painter.add(Shape::closed_line(points, stroke));
                    continue;
                }
                painter.circle_filled(*start, radius, color);
                painter.circle_filled(*end, radius, color);
                painter.add(Shape::line(points, stroke));
            }
        }
    }
}

fn offset(point: kurbo::Point) -> Vec2 {
    Vec2::new(point.x as f32, point.y as f32) - Vec2::splat(GRID / 2.0)
}

fn elements(name: &str) -> Option<&'static str> {
    if name == "gamepad-off" {
        return GAME_CLOSED.lines().find(|line| line.starts_with("<path "));
    }
    SPRITE.lines().find_map(|line| {
        line.strip_prefix("<symbol id=\"")?
            .strip_prefix(name)?
            .strip_prefix("\" viewBox=\"0 0 24 24\">")?
            .strip_suffix("</symbol>")
    })
}
