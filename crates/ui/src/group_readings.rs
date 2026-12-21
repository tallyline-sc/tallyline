// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Original field readings and optional comparison choices.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::group_evidence::{Evidence, Field};
use crate::group_inputs::{Amounts, Descriptions, Editor};
use crate::number_text;
use crate::number_text::DecimalInput;
use egui::{Button, Ui, UiBuilder};
use tallyline_egui::TypeStyle;
use tallyline_shared_kernel::api::model::{CommodityId, PricePerScu, ScuQuantity};
use tallyline_workflows::api::model::{
    FieldSource, NameDecision, ObservedCommodity, ReadingIssue, ShopWorksheet,
};

#[derive(Debug)]
enum Identity {
    Commodity(CommodityId, String),
    Finding(Message),
}

#[derive(Debug)]
pub(crate) struct Readings {
    identity: Identity,
    cards: Vec<Card>,
}

#[derive(Debug)]
struct Card {
    source: FieldSource,
    page: usize,
    position: usize,
    price: Result<PricePerScu, Message>,
    stock: Result<ScuQuantity, Message>,
}

impl Readings {
    pub(crate) fn commodity(&self) -> Option<CommodityId> {
        match self.identity {
            Identity::Commodity(id, _) => Some(id),
            Identity::Finding(_) => None,
        }
    }

    pub(crate) fn new(
        observation: &ObservedCommodity,
        label: impl Fn(CommodityId) -> String,
    ) -> Self {
        let identity = match observation.name() {
            NameDecision::Unique(id) => Identity::Commodity(*id, label(*id)),
            NameDecision::Ambiguous(_) => Identity::Finding(Message::ReviewCardUncertain),
            NameDecision::Unmatched | NameDecision::LimitExceeded => {
                Identity::Finding(Message::ReviewCardUnknown)
            }
        };
        let cards = observation
            .cards()
            .iter()
            .map(|card| Card {
                source: card.source(),
                page: card.page(),
                position: card.position(),
                price: card.numbers().literal_price().map_err(issue),
                stock: card.numbers().literal_quantity().map_err(issue),
            })
            .collect();
        Self { identity, cards }
    }

    pub(crate) fn show(&self, ui: &mut Ui, catalogue: &Catalogue, sheet: Option<&mut Editor<'_>>) {
        let name = match &self.identity {
            Identity::Commodity(_, label) => label,
            Identity::Finding(reason) => catalogue.label(*reason),
        };
        let mut choices = match (&self.identity, sheet) {
            (Identity::Commodity(id, _), Some(editor)) if editor.sheet.selectable(*id) => {
                self.show_differences(ui, catalogue);
                let descriptions = editor.show(ui, catalogue, *id, name);
                Some(Choices {
                    descriptions,
                    sheet: editor.sheet,
                    evidence: editor.evidence,
                    inputs: editor.inputs.for_commodity(*id),
                    name,
                    id: *id,
                })
            }
            _ => None,
        };
        for card in &self.cards {
            ui.strong(catalogue.card_position(card.page, card.position, name));
            let fields = card.labels(catalogue);
            ui.horizontal_wrapped(|ui| {
                for label in &fields {
                    ui.label(TypeStyle::BODY.text(label));
                }
            });
            if let Some(editor) = &mut choices {
                editor.show(ui, catalogue, card, &fields);
            }
        }
    }

    fn show_differences(&self, ui: &mut Ui, catalogue: &Catalogue) {
        if differ(self.cards.iter().filter_map(|card| card.price.ok())) {
            ui.strong(catalogue.label(Message::ReviewChoicePrice));
        }
        if differ(self.cards.iter().filter_map(|card| card.stock.ok())) {
            ui.strong(catalogue.label(Message::ReviewChoiceStock));
        }
    }
}

fn differ<T: Eq>(mut values: impl Iterator<Item = T>) -> bool {
    values
        .next()
        .is_some_and(|first| values.any(|value| value != first))
}

impl Card {
    fn labels(&self, catalogue: &Catalogue) -> [String; 2] {
        [
            catalogue.card_field(
                Message::ReviewCardPrice,
                Message::ReviewCardPriceIssue,
                self.price.map(|value| number_text::price(value, catalogue)),
            ),
            catalogue.card_field(
                Message::ReviewCardStock,
                Message::ReviewCardStockIssue,
                self.stock
                    .map(|value| number_text::quantity(value, catalogue)),
            ),
        ]
    }
}

struct Choices<'a> {
    descriptions: Descriptions,
    sheet: &'a mut ShopWorksheet,
    inputs: &'a mut Amounts,
    evidence: &'a mut Evidence,
    name: &'a str,
    id: CommodityId,
}

impl Choices<'_> {
    fn show(&mut self, ui: &mut Ui, catalogue: &Catalogue, card: &Card, fields: &[String; 2]) {
        let source = card.source;
        let Some(number) = self.evidence.number(source) else {
            return;
        };
        let scope = ui.make_persistent_id((self.id, source.capture(), source.card_index()));
        ui.scope_builder(UiBuilder::new().scope_id(scope), |ui| {
            let [price, stock] = fields;
            if let Ok(value) = card.price {
                if value.is_zero() {
                    ui.label(catalogue.label(Message::ReviewChoiceZero));
                } else {
                    self.choose(ui, catalogue, source, number, Field::Price, price);
                }
            }
            if card.stock.is_ok() {
                self.choose(ui, catalogue, source, number, Field::Stock, stock);
            }
        });
    }

    fn choose(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        source: FieldSource,
        image: usize,
        field: Field,
        label: &str,
    ) {
        let selected = match field {
            Field::Price => self.sheet.price(self.id).and_then(|value| value.source()),
            Field::Stock => self.sheet.stock(self.id).and_then(|value| value.source()),
        } == Some(source);
        let enabled = match field {
            Field::Price => crate::manual_frame::price(&self.inputs.price).is_ok(),
            Field::Stock => self.inputs.stock.parsed::<ScuQuantity>().is_ok(),
        };
        let action = catalogue.label(if selected {
            Message::ReviewChoiceClear
        } else {
            Message::ReviewChoiceUse
        });
        let accessible = catalogue.choice_action(action, image, self.name, label);
        let response = ui
            .scope_builder(
                UiBuilder::new().scope_id(ui.make_persistent_id(field)),
                |ui| {
                    let button = Button::new(tallyline_egui::button_text(accessible))
                        .selected(selected)
                        .wrap();
                    ui.add_enabled(enabled, button)
                },
            )
            .inner;
        if selected {
            self.descriptions.describe(ui, response.id, field, source);
        }
        self.evidence
            .show(ui, catalogue, &response, Some(source), field);
        if response.clicked() && self.apply(field, selected, source) {
            crate::shell::wake_up(ui.ctx());
        }
    }

    fn apply(&mut self, field: Field, selected: bool, source: FieldSource) -> bool {
        let changed = match (field, selected) {
            (Field::Price, false) => self.sheet.choose_price(self.id, source),
            (Field::Price, true) => self.sheet.clear_price(self.id, source),
            (Field::Stock, false) => self.sheet.choose_stock(self.id, source),
            (Field::Stock, true) => self.sheet.clear_stock(self.id, source),
        };
        if changed {
            match field {
                Field::Price => {
                    self.inputs.price =
                        DecimalInput::new(self.sheet.price(self.id).map(|v| v.value()))
                }
                Field::Stock => {
                    self.inputs.stock =
                        DecimalInput::new(self.sheet.stock(self.id).map(|v| v.value()))
                }
            }
        }
        changed
    }
}

pub(crate) fn issue(reason: ReadingIssue) -> Message {
    match reason {
        ReadingIssue::Missing => Message::ReviewCardMissing,
        ReadingIssue::Multiple => Message::ReviewCardMultiple,
        ReadingIssue::Digits => Message::ReviewCardDigits,
        ReadingIssue::Precision => Message::ReviewCardPrecision,
        ReadingIssue::Unreadable => Message::ReviewCardUnreadable,
        ReadingIssue::Currency => Message::ReviewCardCurrency,
    }
}
