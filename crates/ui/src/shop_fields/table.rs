// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Responsive field groups with an adjacent or stacked evidence pane.

use super::comparison;
use super::navigation::{fields_view, navigation, reveal_detail};
use super::selection::{Field, Row, Selection};
use crate::api::Catalogue;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use crate::shell_metrics;
use crate::shop_cards::{Card, Pick, ShopCards};
use crate::shop_comparison::Pair;
use egui::accesskit::Role;
use egui::{Id, Ui, UiBuilder};
use tallyline_reference_data::api::model::ReferenceSnapshot;

pub(super) struct Table<'a> {
    pub(super) id: Id,
    pub(super) catalogue: &'a Catalogue,
    pub(super) snapshot: &'a ReferenceSnapshot,
    pub(super) cards: &'a ShopCards,
    pub(super) pair: Option<&'a Pair>,
    pub(super) selected: &'a mut Option<Selection>,
}

impl Table<'_> {
    pub(super) fn show(&mut self, ui: &mut Ui, image: &AttachmentImage) -> Option<(usize, Pick)> {
        let mut pick = None;
        let continued = self
            .pair
            .is_some_and(|pair| pair.continuity.continues(pair.current.capture()));
        let mut visible = false;
        for (index, card) in self.cards.visible(continued) {
            if let Some(choice) = self.row(ui, Row::Current(index), card, image) {
                pick = Some((index, choice));
            }
            visible |= self
                .selected
                .as_ref()
                .is_some_and(|s| s.row == Row::Current(index));
        }
        if let Some(pair) = self.pair {
            let mut rows = pair.unpaired(self.cards, self.snapshot).peekable();
            if rows.peek().is_some() {
                ui.label(
                    tallyline_egui::TypeStyle::HEADING_3
                        .text(self.catalogue.label(Message::QueueShopOtherRows)),
                );
            }
            for (index, card) in rows {
                let key = Row::Kept {
                    image: pair.retained().number(),
                    index,
                };
                self.row(ui, key, card, pair.image());
                visible |= self.selected.as_ref().is_some_and(|s| s.row == key);
            }
        }
        if !visible {
            *self.selected = None;
        }
        pick
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        key: Row,
        card: Card<'_>,
        image: &AttachmentImage,
    ) -> Option<Pick> {
        let catalogue = self.catalogue;
        let id = self.id.with(key);
        let values = comparison::Values::new(card, self.snapshot, catalogue);
        let row = RowView {
            key,
            id,
            card,
            image,
            catalogue,
            snapshot: self.snapshot,
            cards: self.cards,
            pair: self.pair,
        };
        let [name, price, quantity, sizes] = values.labels(catalogue);
        let group = UiBuilder::new()
            .scope_id(id)
            .accessibility_role(Role::Group)
            .accessibility_label(
                key.label(catalogue, catalogue.shop_row(name, price, quantity, sizes)),
            );
        ui.scope_builder(group, |ui| {
            layout(ui, |table, pane| {
                let button = fields_view(table, catalogue, id, key, &values, self.selected)?;
                row.show_detail(table, pane, self.selected.as_mut()?, &button)
            })
        })
        .inner
    }
}

fn layout<T>(ui: &mut Ui, show: impl FnOnce(&mut Ui, Option<&mut Ui>) -> T) -> T {
    let short = ui.available_width() > ui.clip_rect().height();
    if ui.available_width() >= shell_metrics::MIN_CONTENT_WIDTH || short {
        ui.columns_const(|[table, pane]| show(table, Some(pane)))
    } else {
        show(ui, None)
    }
}

fn panes<'a>(
    table: &'a mut Ui,
    pane: Option<&'a mut Ui>,
    button: &egui::Response,
) -> (&'a mut Ui, Option<&'a mut Ui>) {
    match pane {
        Some(pane) => {
            let navigation_height = shell_metrics::CONTROL + pane.spacing().item_spacing.y;
            align(pane, button.rect.top() - navigation_height);
            (pane, Some(table))
        }
        None => (table, None),
    }
}

pub(crate) fn original(
    ui: &mut Ui,
    catalogue: &Catalogue,
    card: &tallyline_workflows::api::model::OcrCard,
    values: &comparison::Values<'_>,
    image: &AttachmentImage,
    selected: &mut Option<Selection>,
) {
    let key = Row::Original(card.index);
    let id = ui.make_persistent_id(key);
    layout(ui, |table, pane| {
        let Some(button) = fields_view(table, catalogue, id, key, values, selected) else {
            return;
        };
        let Some(choice) = selected else {
            return;
        };
        let (detail, _) = panes(table, pane, &button);
        let scope = id.with((choice.field, Message::QueueShopBack));
        detail.scope_builder(UiBuilder::new().scope_id(scope), |ui| {
            let back = navigation(ui, catalogue, &button);
            let area = choice.evidence(
                ui,
                catalogue,
                image,
                &card.row,
                id,
                values.regions(choice.field),
            );
            reveal_detail(ui, &button, area);
            reveal_detail(ui, &back, area);
        });
    });
}

struct RowView<'a> {
    key: Row,
    id: Id,
    card: Card<'a>,
    image: &'a AttachmentImage,
    catalogue: &'a Catalogue,
    snapshot: &'a ReferenceSnapshot,
    cards: &'a ShopCards,
    pair: Option<&'a Pair>,
}

impl RowView<'_> {
    fn show_detail(
        &self,
        table: &mut Ui,
        pane: Option<&mut Ui>,
        selected: &mut Selection,
        button: &egui::Response,
    ) -> Option<Pick> {
        let (detail, mut controls) = panes(table, pane, button);
        let scope = self.id.with((selected.field, Message::QueueShopBack));
        detail
            .scope_builder(UiBuilder::new().scope_id(scope), |ui| {
                let back = navigation(ui, self.catalogue, button);
                let pick = self.choices(controls.as_deref_mut().unwrap_or(ui), scope, selected);
                if pick.is_some() {
                    button.request_focus();
                }
                let (shown, focus) =
                    self.source(controls.as_deref_mut().unwrap_or(ui), scope, selected);
                if controls.is_some()
                    && let Some(source) = &focus
                {
                    align(ui, source.rect.top());
                }
                let detail = selected.evidence(
                    ui,
                    self.catalogue,
                    shown.image,
                    shown.card.row,
                    self.id,
                    &[],
                );
                reveal_detail(ui, button, detail);
                reveal_detail(ui, &back, detail);
                if let Some(source) = focus {
                    reveal_detail(ui, &source, detail);
                }
                pick
            })
            .inner
    }

    fn choices(&self, ui: &mut Ui, scope: Id, selected: &mut Selection) -> Option<Pick> {
        if self.key.image().is_some()
            || selected.field != Field::Commodity
            || selected.retained.is_some()
        {
            return None;
        }
        let options = UiBuilder::new().scope_id(scope.with(Message::QueueShopPick));
        ui.scope_builder(options, |ui| {
            self.card.options(
                ui,
                self.catalogue,
                self.snapshot,
                &mut selected.candidate_start,
            )
        })
        .inner
    }

    fn source(
        &self,
        ui: &mut Ui,
        scope: Id,
        selected: &mut Selection,
    ) -> (comparison::Original<'_>, Option<egui::Response>) {
        let original = comparison::Original {
            card: self.card,
            image: self.image,
        };
        if self.key.image().is_some() {
            return (original, None);
        }
        let sources = comparison::Sources {
            original,
            cards: self.cards,
            pair: self.pair,
            snapshot: self.snapshot,
        };
        let builder = UiBuilder::new().scope_id(scope.with(Message::QueueShopSource));
        ui.scope_builder(builder, |ui| sources.choose(ui, self.catalogue, selected))
            .inner
    }
}

fn align(ui: &mut Ui, y: f32) {
    let gap = y - ui.cursor().top();
    if gap > 0. {
        ui.add_space(gap);
    }
}
