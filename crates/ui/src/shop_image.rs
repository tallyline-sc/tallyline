// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Focused evidence on the masked shop, using the same tiles for both views.

use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::shell_metrics;
use crate::shop_zoom;
use egui::{Rect, Shape, Stroke, Ui, UiBuilder};
use tallyline_workflows::api::model::ShopRegion;

pub(crate) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    image: &AttachmentImage,
    region: &ShopRegion,
) -> Rect {
    let [x, y, width, height] = region.bounds();
    let crop = Rect::from_min_size(
        egui::pos2(x as f32, y as f32),
        egui::vec2(width as f32, height as f32),
    );
    if !crop.is_positive() || !image.bounds().contains_rect(crop) {
        return ui
            .label(catalogue.label(Message::AttachmentInspectDisplay))
            .rect;
    }

    let scope = ui.make_persistent_id(Message::QueueShopDetail);
    let detail = |ui: &mut Ui| {
        ui.scope_builder(UiBuilder::new().scope_id(scope), |ui| {
            shop_zoom::show(ui, catalogue, image, crop, region.digit_height())
        })
        .inner
    };
    let width = ui.available_width();
    let landscape = width > ui.clip_rect().height();
    if width >= shell_metrics::MIN_CONTENT_WIDTH || landscape {
        ui.columns_const(|[left, right]| {
            overview(left, catalogue, image, region).union(detail(right))
        })
    } else {
        overview(ui, catalogue, image, region).union(detail(ui))
    }
}

fn overview(
    ui: &mut Ui,
    catalogue: &Catalogue,
    image: &AttachmentImage,
    region: &ShopRegion,
) -> Rect {
    let source = image.bounds();
    let scale = (ui.available_width() / source.width())
        .min(ui.clip_rect().height() / 4.0 / source.height())
        .min(1.0);
    let target = image.show_aligned(
        ui,
        catalogue.label(Message::QueueShopOverview),
        source,
        scale,
    );
    if !ui.is_rect_visible(target) {
        return target;
    }
    let corners = region
        .corners()
        .map(|[x, y]| target.min + egui::vec2(x as f32, y as f32) * scale);
    let painter = ui.painter().with_clip_rect(target);
    let outline = ui.visuals().widgets.active.bg_stroke;
    let backing = Stroke::new(outline.width * 2.0, ui.visuals().extreme_bg_color);
    for stroke in [backing, outline] {
        painter.add(Shape::closed_line(corners.to_vec(), stroke));
    }
    target
}
