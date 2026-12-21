// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Field navigation and source selection for masked shop readings.

mod comparison;
mod navigation;
mod selection;
mod table;

pub(crate) use self::comparison::Values;
pub(crate) use self::navigation::navigation as detail_navigation;
pub(crate) use self::selection::{Field, Row, Selection};
use self::table::Table;
pub(crate) use self::table::original as original_fields;
use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::shop_cards::ShopCards;
use crate::shop_comparison::Pair;
use egui::{Id, Ui};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_workflows::api::model::ShopPreview;

pub(crate) struct ShopReview {
    id: Id,
    pub(crate) cards: ShopCards,
    selected: Option<Selection>,
}

impl ShopReview {
    pub(crate) fn new(
        ticket: crate::inspection_ticket::InspectionTicket,
        rows: ShopPreview,
    ) -> Self {
        Self {
            id: Id::unique((Message::QueueShopRead, ticket.0)),
            cards: ShopCards::new(rows),
            selected: None,
        }
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.selected.is_some()
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected = None;
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.cards.preview.local_rows().is_empty()
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
        image: &AttachmentImage,
        pair: Option<&Pair>,
    ) {
        let pick = Table {
            id: self.id,
            catalogue,
            snapshot,
            cards: &self.cards,
            pair,
            selected: &mut self.selected,
        }
        .show(ui, image);
        if let Some((index, choice)) = pick {
            self.cards.choose(index, choice);
            if let Some(selection) = &mut self.selected {
                selection.switch_to(None);
            }
            crate::shell::wake_up(ui.ctx());
        }
    }
}
