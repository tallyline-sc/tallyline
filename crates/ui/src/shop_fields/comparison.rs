// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Switch between original field regions without choosing a report value.

use super::selection::{Field, Selection};
use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::number_text;
use crate::shop_cards::{Card, ShopCards};
use crate::shop_comparison::Pair;
use egui::{Button, Ui};
use std::borrow::Cow;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_workflows::api::model::ShopPreviewRow;

pub(crate) struct Values<'a> {
    name: Cow<'a, str>,
    original: Option<crate::ocr_reading::Original>,
    price: Option<String>,
    quantity: Option<String>,
    sizes: Option<String>,
}

impl<'a> Values<'a> {
    pub(super) fn new(
        card: Card<'_>,
        snapshot: &'a ReferenceSnapshot,
        catalogue: &'a Catalogue,
    ) -> Self {
        Self::from_row(card.row, card.name(snapshot, catalogue), catalogue)
    }

    pub(crate) fn original(
        card: &tallyline_workflows::api::model::OcrCard,
        catalogue: &'a Catalogue,
        theme: tallyline_egui::Theme,
        exceeded_limit: Option<std::num::NonZeroU32>,
    ) -> Self {
        use tallyline_workflows::api::model::{NameDecision, ShopChoice};
        let name = match card.choice {
            ShopChoice::Selected(id) => {
                Cow::Owned(catalogue.manual_commodity(Message::HomeOcrSelectedId, id))
            }
            ShopChoice::Excluded => Cow::Borrowed(catalogue.label(Message::QueueShopExcluded)),
            ShopChoice::Pending => match &card.row.commodity.value {
                NameDecision::Unique(id) => {
                    Cow::Owned(catalogue.manual_commodity(Message::HomeOcrOriginalId, *id))
                }
                NameDecision::Ambiguous(_) => {
                    Cow::Borrowed(catalogue.label(Message::ReviewCardUncertain))
                }
                NameDecision::Unmatched | NameDecision::LimitExceeded => {
                    Cow::Borrowed(catalogue.label(Message::ReviewCardUnknown))
                }
            },
        };
        let row = &card.row;
        let mut values = Self::from_row(row, name, catalogue);
        values.original = Some(crate::ocr_reading::Original::new(
            card,
            catalogue,
            theme,
            exceeded_limit,
        ));
        let reason = |error| {
            catalogue
                .label(crate::group_readings::issue(error))
                .to_owned()
        };
        if let Err(error) = row.price.value {
            values.price = Some(reason(error));
        }
        if let Err(error) = row.quantity.value {
            values.quantity = Some(reason(error));
        }
        values
    }

    pub(crate) fn hint(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        field: &egui::Response,
        kind: Field,
    ) -> egui::Rect {
        if let Some(original) = &self.original {
            original.hint(ui, catalogue, field, kind)
        } else {
            field.rect
        }
    }

    pub(super) fn regions(&self, field: Field) -> &[String] {
        self.original
            .as_ref()
            .map_or(&[], |original| original.regions(field))
    }

    fn from_row(row: &ShopPreviewRow, name: Cow<'a, str>, catalogue: &Catalogue) -> Self {
        Self {
            name,
            original: None,
            price: row
                .price
                .value
                .ok()
                .map(|n| number_text::price(n, catalogue)),
            quantity: row
                .quantity
                .value
                .ok()
                .map(|n| number_text::quantity(n, catalogue)),
            sizes: row
                .sizes
                .value
                .as_deref()
                .map(|sizes| number_text::container_sizes(sizes.iter().copied())),
        }
    }

    pub(super) fn labels(&self, catalogue: &'a Catalogue) -> [&str; 4] {
        let unknown = catalogue.label(Message::QueueShopUncertain);
        [
            &self.name,
            self.price.as_deref().unwrap_or(unknown),
            self.quantity.as_deref().unwrap_or(unknown),
            self.sizes.as_deref().unwrap_or(unknown),
        ]
    }

    pub(crate) fn label(&self, catalogue: &'a Catalogue, field: Field) -> String {
        let [name, price, quantity, sizes] = self.labels(catalogue);
        match field {
            Field::Commodity => catalogue.shop_field(Message::QueueShopCommodity, name),
            Field::Price => catalogue.shop_field(Message::QueueShopPrice, price),
            Field::Quantity => catalogue.shop_field(Message::QueueShopQuantity, quantity),
            Field::Sizes => catalogue.shop_field(Message::QueueShopSizes, sizes),
        }
    }
}

pub(super) struct Original<'a> {
    pub(super) card: Card<'a>,
    pub(super) image: &'a AttachmentImage,
}

pub(super) struct Sources<'a> {
    pub(super) original: Original<'a>,
    pub(super) cards: &'a ShopCards,
    pub(super) pair: Option<&'a Pair>,
    pub(super) snapshot: &'a ReferenceSnapshot,
}

impl<'a> Sources<'a> {
    pub(super) fn choose(
        self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        selection: &mut Selection,
    ) -> (Original<'a>, Option<egui::Response>) {
        let Some(pair) = self.pair else {
            selection.switch_to(None);
            return (self.original, None);
        };
        let card = self.original.card;
        let matched = pair.matching_row(self.cards, self.snapshot, card);
        let Some(other) = matched else {
            selection.switch_to(None);
            ui.label(catalogue.label(Message::QueueShopNoMatch));
            return (self.original, None);
        };
        if differs(selection.field, card.row, other.row) {
            ui.label(catalogue.label(Message::QueueShopDifference));
        }
        let focused = ui
            .scope_builder(
                egui::UiBuilder::new().scope_id(ui.make_persistent_id(Message::QueueShopNoMatch)),
                |ui| selection.source_controls(ui, catalogue, self.snapshot, pair, card, other),
            )
            .inner;
        let shown = if selection.retained.is_some() {
            Original {
                card: other,
                image: pair.image(),
            }
        } else {
            self.original
        };
        (shown, focused)
    }
}

impl Selection {
    fn source_controls(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
        pair: &Pair,
        row: Card<'_>,
        other: Card<'_>,
    ) -> Option<egui::Response> {
        let current = pair.current.number();
        let kept = pair.retained().number();
        if self.retained != Some(kept) {
            self.switch_to(None);
        }
        let mut focused = None;
        for (source, number, reading) in [(None, current, row), (Some(kept), kept, other)] {
            let values = Values::new(reading, snapshot, catalogue);
            let label = catalogue.shop_source(number, values.label(catalogue, self.field));
            let button = Button::new(tallyline_egui::button_text(&label))
                .selected(self.retained == source)
                .wrap();
            let response = ui.add(button);
            if response.clicked() {
                self.switch_to(source);
            }
            if response.has_focus() {
                focused = Some(response);
            }
        }
        focused
    }
}

fn differs(field: Field, current: &ShopPreviewRow, other: &ShopPreviewRow) -> bool {
    match field {
        Field::Commodity => false,
        Field::Sizes => {
            matches!((&current.sizes.value, &other.sizes.value), (Some(a), Some(b)) if a != b)
        }
        Field::Price => {
            matches!((current.price.value, other.price.value), (Ok(a), Ok(b)) if a != b)
        }
        Field::Quantity => {
            matches!((current.quantity.value, other.quantity.value), (Ok(a), Ok(b)) if a != b)
        }
    }
}
