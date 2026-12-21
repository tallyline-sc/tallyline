// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One source-scale preview assembled from renderer-sized textures.

use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::{Color32, ColorImage, Context, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2};
use tallyline_reporting::api::model::AttachmentRegion;
use tallyline_shared_kernel::api::model::ImageRaster;

/// Keep scroll coordinates precise to one egui layout step across the full crop.
pub(crate) const MAX_PREVIEW_EDGE: f32 = egui::emath::GUI_ROUNDING / f32::EPSILON;

struct Tile {
    offset: Vec2,
    texture: TextureHandle,
}

pub(crate) struct AttachmentImage {
    size: Vec2,
    largest_edge: usize,
    tiles: Vec<Tile>,
}

impl AttachmentImage {
    pub(crate) fn load(context: &Context, raster: &ImageRaster, side: usize) -> Option<Self> {
        let width = raster.width() as usize;
        let height = raster.height() as usize;
        if side == 0 || width.max(height) as f32 > MAX_PREVIEW_EDGE {
            return None;
        }
        let mut tiles = Vec::new();
        for top in (0..height).step_by(side) {
            let rows = side.min(height - top);
            for left in (0..width).step_by(side) {
                let columns = side.min(width - left);
                let mut pixels = Vec::with_capacity(rows * columns);
                for y in top..top + rows {
                    let start = y * width + left;
                    let row = raster.argb().get(start..start + columns)?;
                    pixels.extend(row.iter().map(|pixel| {
                        let [a, r, g, b] = pixel.to_be_bytes();
                        Color32::from_rgba_unmultiplied(r, g, b, a)
                    }));
                }
                let texture = context.load_texture(
                    "manual-private-preview",
                    ColorImage::new([columns, rows], pixels),
                    TextureOptions::NEAREST,
                );
                tiles.push(Tile {
                    offset: egui::vec2(left as f32, top as f32),
                    texture,
                });
            }
        }
        Some(Self {
            size: egui::vec2(width as f32, height as f32),
            largest_edge: side.min(width.max(height)),
            tiles,
        })
    }

    pub(crate) fn fits(&self, side: usize) -> bool {
        self.largest_edge <= side
    }

    pub(crate) fn bounds(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.size)
    }

    pub(crate) fn show(&self, ui: &mut Ui, catalogue: &Catalogue) {
        self.show_region(
            ui,
            catalogue.label(Message::AttachmentPreviewAlt),
            None,
            1.0,
        );
    }

    pub(crate) fn can_enlarge(&self) -> bool {
        self.size.max_elem() * 2.0 <= MAX_PREVIEW_EDGE
    }

    pub(crate) fn show_region(
        &self,
        ui: &mut Ui,
        alt: &str,
        crop: Option<AttachmentRegion>,
        scale: f32,
    ) {
        let source = crop.map_or_else(
            || self.bounds(),
            |region| {
                let [x, y, width, height] = region.rectangle();
                Rect::from_min_size(
                    egui::pos2(x as f32, y as f32),
                    egui::vec2(width as f32, height as f32),
                )
            },
        );
        let region = allocate(ui, alt, source.size() * scale);
        self.paint(ui, source, region.min, scale);
    }

    /// Aligns the origin to physical pixels without rounding the scaled source extent.
    pub(crate) fn show_aligned(&self, ui: &mut Ui, alt: &str, source: Rect, scale: f32) -> Rect {
        use egui::emath::GuiRounding as _;

        let size = source.size() * scale;
        let area = allocate(ui, alt, size);
        let origin = area.min.round_to_pixels(ui.pixels_per_point());
        self.paint(ui, source, origin, scale);
        Rect::from_min_size(origin, size)
    }

    fn paint(&self, ui: &Ui, source: Rect, origin: Pos2, scale: f32) {
        for tile in &self.tiles {
            let size = tile.texture.resolution_vec2();
            let tile_rect = Rect::from_min_size(tile.offset.to_pos2(), size);
            let visible = tile_rect.intersect(source);
            if !visible.is_positive() {
                continue;
            }
            let rect = Rect::from_min_max(
                origin + (visible.min - source.min) * scale,
                origin + (visible.max - source.min) * scale,
            );
            if ui.is_rect_visible(rect) {
                let uv = Rect::from_min_max(
                    ((visible.min - tile_rect.min) / size).to_pos2(),
                    ((visible.max - tile_rect.min) / size).to_pos2(),
                );
                ui.painter()
                    .image(tile.texture.id(), rect, uv, Color32::WHITE);
            }
        }
    }
}

fn allocate(ui: &mut Ui, alt: &str, size: Vec2) -> Rect {
    let (region, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, ui.is_enabled(), alt));
    region
}
