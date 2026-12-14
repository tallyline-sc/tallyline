// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One source-scale preview assembled from renderer-sized textures.

use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions, Ui, Vec2};
use tallyline_shared_kernel::api::model::ImageRaster;

/// Keep scroll coordinates precise to one egui layout step across the full crop.
const MAX_PREVIEW_EDGE: f32 = egui::emath::GUI_ROUNDING / f32::EPSILON;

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

    pub(crate) fn show(&self, ui: &mut Ui, catalogue: &Catalogue) {
        let (region, response) = ui.allocate_exact_size(self.size, egui::Sense::hover());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Image,
                ui.is_enabled(),
                catalogue.label(Message::AttachmentPreviewAlt),
            )
        });
        let uv = Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.0));
        for tile in &self.tiles {
            let rect =
                Rect::from_min_size(region.min + tile.offset, tile.texture.resolution_vec2());
            if ui.is_rect_visible(rect) {
                ui.painter()
                    .image(tile.texture.id(), rect, uv, Color32::WHITE);
            }
        }
    }
}
