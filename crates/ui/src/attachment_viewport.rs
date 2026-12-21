// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-scale panning and magnification of a private image.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use egui::{ScrollArea, Ui, Vec2};
use tallyline_reporting::api::model::AttachmentRegion;

const VIEWPORT_HEIGHT: f32 = 260.0;

#[derive(Default)]
pub(crate) struct Viewport {
    enlarged: bool,
    position: Option<Vec2>,
    focus: Option<Message>,
}

impl Viewport {
    pub(crate) fn rewind(&mut self) {
        self.position = Some(Vec2::ZERO);
        self.focus = None;
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        image: &AttachmentImage,
        selection: Option<AttachmentRegion>,
        alt: Message,
    ) {
        let (heading, zoom, scale) = if self.enlarged {
            (Message::AttachmentZoomed, Message::AttachmentZoomOut, 2.0)
        } else {
            (Message::AttachmentFullSize, Message::AttachmentZoomIn, 1.0)
        };
        ui.label(catalogue.label(heading));
        let mut area = ScrollArea::both()
            .id_salt("private-preview-scroll")
            .max_height(VIEWPORT_HEIGHT);
        if let Some(offset) = self.position.take() {
            area = area.scroll_offset(offset);
        }
        let view = area.show(ui, |ui| {
            image.show_region(ui, catalogue.label(alt), selection, scale)
        });
        let offset = view.state.clamped_offset();
        let page = view.inner_rect.size();
        let maximum = (view.content_size - page).max(Vec2::ZERO);
        let focus = self.focus.take();
        ui.horizontal_wrapped(|ui| {
            if attachment_controls::named_action(
                ui,
                catalogue,
                Message::AttachmentZoomIn,
                zoom,
                self.enlarged || image.can_enlarge(),
            ) {
                self.enlarged = !self.enlarged;
                self.position = Some(offset * if self.enlarged { 2.0 } else { 0.5 });
            }
            for (limit, direction, back, next) in [
                (
                    maximum.x,
                    Vec2::X,
                    Message::AttachmentPanLeft,
                    Message::AttachmentPanRight,
                ),
                (
                    maximum.y,
                    Vec2::Y,
                    Message::AttachmentPanUp,
                    Message::AttachmentPanDown,
                ),
            ] {
                if limit > 0.0 {
                    for (key, opposite, step) in [(back, next, -direction), (next, back, direction)]
                    {
                        let advance =
                            |from: Vec2| (from + page.floor() * step).clamp(Vec2::ZERO, maximum);
                        let target = advance(offset);
                        let button =
                            attachment_controls::button(ui, catalogue, key, key, target != offset);
                        if focus == Some(key) && button.enabled() {
                            button.request_focus();
                            crate::control_focus::reveal(ui, &button);
                        }
                        if button.clicked() {
                            self.position = Some(target);
                            if button.has_focus() && advance(target) == target {
                                self.focus = Some(opposite);
                            }
                        }
                    }
                }
            }
        });
    }
}
