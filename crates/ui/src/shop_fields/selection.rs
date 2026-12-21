// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selected shop row, image and inspection area.

use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::control_focus;
use crate::group_readings;
use crate::shop_image;
use egui::{Button, Id, Ui, UiBuilder};
use tallyline_workflows::api::model::{ShopPreviewRow, ShopRegion};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Row {
    Current(usize),
    Original(usize),
    Kept { image: usize, index: usize },
}

impl Row {
    pub(super) fn label(self, catalogue: &Catalogue, field: String) -> String {
        match self {
            Self::Current(_) | Self::Original(_) => field,
            Self::Kept { image, index } => catalogue.shop_unpaired(image, index + 1, &field),
        }
    }

    pub(super) fn image(self) -> Option<usize> {
        match self {
            Self::Current(_) | Self::Original(_) => None,
            Self::Kept { image, .. } => Some(image),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Field {
    Commodity,
    Price,
    Quantity,
    Sizes,
}

impl Field {
    pub(crate) const ALL: [Self; 4] = [Self::Commodity, Self::Price, Self::Quantity, Self::Sizes];
}

pub(crate) struct Selection {
    pub(crate) row: Row,
    pub(crate) field: Field,
    area: Option<usize>,
    pub(super) retained: Option<usize>,
    pub(super) candidate_start: usize,
}

impl Selection {
    pub(crate) fn new(row: Row, field: Field) -> Self {
        Self {
            row,
            field,
            area: None,
            retained: row.image(),
            candidate_start: 0,
        }
    }

    pub(crate) fn focus(selected: &mut Option<Self>, row: Row, field: Field) -> bool {
        if selected
            .as_ref()
            .is_some_and(|active| active.row == row && active.field == field)
        {
            return false;
        }
        *selected = Some(Self::new(row, field));
        true
    }

    pub(super) fn switch_to(&mut self, retained: Option<usize>) {
        if self.retained != retained {
            self.area = None;
            self.retained = retained;
        }
    }

    pub(crate) fn evidence(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        image: &AttachmentImage,
        row: &ShopPreviewRow,
        id: Id,
        descriptions: &[String],
    ) -> egui::Rect {
        let (regions, issue) = match self.field {
            Field::Commodity => (&row.commodity.regions, None),
            Field::Price => (&row.price.regions, row.price.value.err()),
            Field::Quantity => (&row.quantity.regions, row.quantity.value.err()),
            Field::Sizes => (&row.sizes.regions, None),
        };
        if let Some(reason) = issue
            && !matches!(self.row, Row::Original(_))
        {
            ui.label(catalogue.label(group_readings::issue(reason)));
        }
        let source = match regions.as_slice() {
            [] => {
                let message = if self.retained.is_some() {
                    Message::QueueShopKeptMissing
                } else {
                    Message::QueueShopMissing
                };
                return ui.label(catalogue.label(message)).rect;
            }
            [single] => Some(single),
            many => self.choose(ui, catalogue, many, descriptions),
        };
        if let Some(source) = source {
            let detail = id.with((
                self.field,
                self.retained,
                self.area,
                Message::QueueShopDetail,
            ));
            ui.scope_builder(UiBuilder::new().scope_id(detail), |ui| {
                shop_image::show(ui, catalogue, image, source)
            })
            .inner
        } else {
            ui.min_rect()
        }
    }

    fn choose<'a>(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        regions: &'a [ShopRegion],
        descriptions: &[String],
    ) -> Option<&'a ShopRegion> {
        ui.horizontal_wrapped(|ui| {
            for index in 0..regions.len() {
                let label = catalogue.shop_region(index + 1, regions.len());
                let button = Button::new(tallyline_egui::button_text(&label))
                    .selected(self.area == Some(index))
                    .wrap();
                let response = ui.add(button);
                if let Some(text) = descriptions.get(index) {
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_description(text.as_str())
                    });
                }
                control_focus::retain(ui, &response);
                if response.clicked() {
                    self.area = Some(index);
                }
            }
        });
        self.area.and_then(|index| regions.get(index))
    }
}
