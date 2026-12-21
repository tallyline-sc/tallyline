// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent keyboard viewports for one pair of masked terminal panels.

use crate::api::Catalogue;
use crate::attachment_controls::status;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::panel_inspection::PanelView;
use egui::accesskit::Role;
use egui::{Ui, UiBuilder};
use tallyline_egui::TypeStyle;
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    views: &mut [PanelView; 2],
    location_raster: &ImageRaster,
    shop_raster: &ImageRaster,
    before: impl FnOnce(&mut Ui, &AttachmentImage),
) {
    let [location, shop] = views;
    location.load(ui, location_raster);
    shop.load(ui, shop_raster);
    let (Some(left), Some(right)) = (&location.image, &shop.image) else {
        status(ui, catalogue, Message::AttachmentInspectDisplay);
        return;
    };
    before(ui, right);
    for (view, image, name) in [
        (&mut location.viewport, left, Message::AttachmentLocationAlt),
        (&mut shop.viewport, right, Message::AttachmentShopAlt),
    ] {
        group(ui, catalogue, name, |ui| {
            view.show(ui, catalogue, image, None, name);
        });
    }
}

fn group(ui: &mut Ui, catalogue: &Catalogue, title: Message, content: impl FnOnce(&mut Ui)) {
    let label = catalogue.label(title);
    ui.scope_builder(
        UiBuilder::new()
            .scope_id(ui.make_persistent_id(title))
            .accessibility_role(Role::Group)
            .accessibility_label(label),
        |ui| {
            ui.label(TypeStyle::HEADING_3.text(label));
            content(ui);
        },
    );
}

impl PanelView {
    pub(crate) fn load(&mut self, ui: &Ui, raster: &ImageRaster) {
        let side = ui.input(|input| input.max_texture_side);
        if self.image.as_ref().is_none_or(|image| !image.fits(side)) {
            self.image = AttachmentImage::load(ui.ctx(), raster, side).map(std::sync::Arc::new);
            self.viewport.rewind();
        }
    }
}
