// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Physical-pixel magnification and keyboard inspection for a single field.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::attachment_image::{AttachmentImage, MAX_PREVIEW_EDGE};
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Rect, Response, ScrollArea, Ui, Vec2};
use tallyline_egui::TypeStyle;

#[derive(Clone, Copy, Default)]
struct ShopZoom {
    extra: u32,
    position: Option<Vec2>,
    focus: Option<Message>,
}

pub(crate) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    image: &AttachmentImage,
    crop: Rect,
    digit_height: Option<u32>,
) -> Rect {
    let density = ui.pixels_per_point();
    let limit = (MAX_PREVIEW_EDGE * density / crop.size().max_elem()).floor() as u32;
    let minimum = readable_scale(ui, digit_height).filter(|factor| *factor <= limit);
    let base = minimum.unwrap_or_else(|| (density.ceil() as u32).max(1).min(limit));
    if base == 0 {
        return ui
            .label(catalogue.label(Message::AttachmentInspectDisplay))
            .rect;
    }

    let id = ui.scope_id();
    let mut zoom = ui
        .ctx()
        .data(|data| data.get_temp::<ShopZoom>(id))
        .unwrap_or_default();
    zoom.extra = zoom.extra.min(limit - base);
    let factor = base + zoom.extra;
    let mut area = ScrollArea::both()
        .id_salt(Message::QueueShopDetail)
        .max_height(ui.clip_rect().height() / 2.0);
    if let Some(position) = zoom.position.take() {
        area = area.scroll_offset(position);
    }
    let view = area.show(ui, |ui| {
        let label = catalogue.label(Message::QueueShopDetail);
        image.show_aligned(ui, label, crop, factor as f32 / density)
    });
    if minimum.is_none() {
        ui.label(catalogue.label(Message::QueueShopUnmeasured));
    }
    let offset = view.state.clamped_offset();
    let page = view.inner_rect.size();
    let maximum = (view.content_size - page).max(Vec2::ZERO);
    ui.horizontal_wrapped(|ui| {
        let focus = zoom.focus.take();
        let more = Message::QueueShopZoomIn;
        let less = Message::QueueShopZoomOut;
        let enlarge = button(ui, catalogue, more, focus, factor < limit);
        let reduce = button(ui, catalogue, less, focus, zoom.extra > 0);
        if enlarge.clicked() {
            zoom.extra += 1;
            if enlarge.has_focus() && factor + 1 == limit {
                zoom.focus = Some(less);
            }
        } else if reduce.clicked() {
            zoom.extra -= 1;
            if reduce.has_focus() && zoom.extra == 0 {
                zoom.focus = Some(more);
            }
        }
        if base + zoom.extra != factor {
            zoom.position = Some(offset * ((base + zoom.extra) as f32 / factor as f32));
        }
        zoom.pan(ui, catalogue, focus, offset, page, maximum);
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, zoom));
    view.inner_rect.intersect(view.inner)
}

fn readable_scale(ui: &Ui, digit_height: Option<u32>) -> Option<u32> {
    let digits = digit_height.filter(|height| *height > 0)?;
    let font = TypeStyle::BODY.font_id();
    let colour = ui.visuals().text_color();
    ui.ctx().fonts_mut(|fonts| {
        if !fonts.has_glyph(&font, 'H') {
            return None;
        }
        // The atlas UV edges enclose only the rasterised glyph, excluding line spacing.
        let galley = fonts.layout_no_wrap("H".into(), font, colour);
        let glyph = galley.rows.first()?.glyphs.first()?;
        let [_, top] = glyph.uv_rect.min;
        let [_, bottom] = glyph.uv_rect.max;
        let cap = u32::from(bottom.checked_sub(top)?);
        (cap > 0).then(|| (2 * cap).div_ceil(digits))
    })
}

impl ShopZoom {
    fn pan(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        focus: Option<Message>,
        offset: Vec2,
        page: Vec2,
        maximum: Vec2,
    ) {
        let horizontal = (Message::AttachmentPanLeft, Message::AttachmentPanRight);
        let vertical = (Message::AttachmentPanUp, Message::AttachmentPanDown);
        for (limit, axis, (back, next)) in [
            (maximum.x, Vec2::X, horizontal),
            (maximum.y, Vec2::Y, vertical),
        ] {
            if limit <= 0.0 {
                continue;
            }
            for (key, opposite, direction) in [(back, next, -axis), (next, back, axis)] {
                let advance =
                    |from: Vec2| (from + page.floor() * direction).clamp(Vec2::ZERO, maximum);
                let target = advance(offset);
                let action = button(ui, catalogue, key, focus, target != offset);
                if action.clicked() {
                    self.position = Some(target);
                    if action.has_focus() && advance(target) == target {
                        self.focus = Some(opposite);
                    }
                }
            }
        }
    }
}

fn button(
    ui: &mut Ui,
    catalogue: &Catalogue,
    key: Message,
    focus: Option<Message>,
    enabled: bool,
) -> Response {
    let response = attachment_controls::button(ui, catalogue, key, key, enabled);
    if focus == Some(key) && response.enabled() {
        response.request_focus();
        control_focus::reveal(ui, &response);
    }
    response
}
