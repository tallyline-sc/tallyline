// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source images for one open comparison, retained on the UI thread.

use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::{control_focus, shop_image};
use egui::{Id, Response, Ui, UiBuilder};
use std::sync::Arc;
use tallyline_workflows::api::model::{FieldSource, ShopPreview, ShopSource};

pub(crate) struct Original {
    pub(crate) source: ShopSource,
    pub(crate) image: Arc<AttachmentImage>,
    pub(crate) preview: Arc<ShopPreview>,
}

pub(crate) struct Evidence {
    current: Original,
    kept: Option<Original>,
    active: Option<Id>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Field {
    Price,
    Stock,
}

impl Evidence {
    pub(crate) fn new(current: Original, kept: Option<Original>) -> Self {
        Self {
            current,
            kept,
            active: None,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.active = None;
    }

    pub(crate) fn active(&self) -> bool {
        self.active.is_some()
    }

    fn original(&self, source: FieldSource) -> Option<&Original> {
        std::iter::once(&self.current)
            .chain(&self.kept)
            .find(|image| image.source.capture() == source.capture())
    }

    pub(crate) fn number(&self, source: FieldSource) -> Option<usize> {
        Some(self.original(source)?.source.number())
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        target: &Response,
        source: Option<FieldSource>,
        field: Field,
    ) {
        if source.is_none() {
            control_focus::retain(ui, target);
        }
        if target.has_focus() || target.clicked() {
            let next = source.map(|_| target.id);
            if self.active != next {
                self.active = next;
                crate::shell::wake_up(ui.ctx());
            }
        }
        if self.active != Some(target.id) {
            return;
        }
        let Some(source) = source else {
            self.reset();
            return;
        };
        let scope = target
            .id
            .with((source.capture(), source.card_index(), field));
        let detail = ui
            .scope_builder(UiBuilder::new().scope_id(scope), |ui| {
                self.render(ui, catalogue, source, field)
            })
            .inner;
        control_focus::reveal_detail(ui, target, detail);
    }

    fn render(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        source: FieldSource,
        field: Field,
    ) -> egui::Rect {
        if let Some(original) = self.original(source)
            && let Some(row) = original.preview.candidate_at(source.card_index())
        {
            let regions = match field {
                Field::Price => &row.price.regions,
                Field::Stock => &row.quantity.regions,
            };
            if let [region] = regions.as_slice() {
                return shop_image::show(ui, catalogue, &original.image, region);
            }
        }
        ui.label(catalogue.label(Message::QueueShopMissing)).rect
    }
}
