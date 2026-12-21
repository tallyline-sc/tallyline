// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local numeric corrections for the lifetime of a single comparison.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::group_evidence::{Evidence, Field};
use crate::group_overview::{Overview, Target};
use crate::manual_frame;
use crate::manual_input;
use crate::number_text::DecimalInput;
use crate::{manual_review_details, manual_review_text};
use egui::Ui;
use std::collections::HashMap;
use tallyline_egui::{NumericUnit, Theme};
use tallyline_reference_data::api::model::PriorReferenceSource;
use tallyline_reporting::api::ManualReviewer;
use tallyline_shared_kernel::api::model::{CommodityId, PricePerScu, ScuQuantity};
use tallyline_workflows::api::model::{FieldSource, ShopComparison, ShopValue, ShopWorksheet};

#[derive(Default)]
pub(crate) struct Inputs {
    amounts: HashMap<CommodityId, Amounts>,
    overview: Overview,
}

pub(crate) struct Editor<'a> {
    pub(crate) sheet: &'a mut ShopWorksheet,
    pub(crate) evidence: &'a mut Evidence,
    pub(crate) inputs: &'a mut Inputs,
    pub(crate) theme: Theme,
    pub(crate) reviewer: Option<&'a ManualReviewer>,
}

pub(crate) struct Amounts {
    pub(crate) price: DecimalInput,
    pub(crate) stock: DecimalInput,
}

impl Inputs {
    pub(crate) fn has_pending(&self, sheet: &ShopWorksheet) -> bool {
        self.amounts.iter().any(|(&id, amounts)| {
            [Field::Price, Field::Stock]
                .into_iter()
                .any(|field| matches!(amounts.state(sheet, Target(id, field)), EditState::Pending))
        })
    }

    pub(crate) fn for_commodity(&mut self, id: CommodityId) -> &mut Amounts {
        self.amounts.entry(id).or_default()
    }
}

impl Default for Amounts {
    fn default() -> Self {
        Self {
            price: DecimalInput::new(None::<PricePerScu>),
            stock: DecimalInput::new(None::<ScuQuantity>),
        }
    }
}

#[derive(Default)]
pub(crate) struct Descriptions {
    price: Option<(FieldSource, String)>,
    stock: Option<(FieldSource, String)>,
}

impl Descriptions {
    fn field(&mut self, field: Field) -> &mut Option<(FieldSource, String)> {
        match field {
            Field::Price => &mut self.price,
            Field::Stock => &mut self.stock,
        }
    }

    pub(crate) fn describe(
        &mut self,
        ui: &Ui,
        target: egui::Id,
        field: Field,
        source: FieldSource,
    ) {
        if let Some((_, text)) = self.field(field).take_if(|(card, _)| *card == source) {
            ui.ctx().accesskit_node_builder(target, |node| {
                node.set_description(text);
                node.set_live(egui::accesskit::Live::Polite);
            });
        }
    }
}

impl Editor<'_> {
    pub(crate) fn overview(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        commodities: impl Iterator<Item = CommodityId>,
    ) {
        let overview = &mut self.inputs.overview;
        overview.start(ui);
        let Some(policy) = self.reviewer else {
            return;
        };
        for id in commodities {
            let Some(inputs) = self.inputs.amounts.get(&id) else {
                continue;
            };
            for field in [Field::Price, Field::Stock] {
                let target = Target(id, field);
                match inputs.state(self.sheet, target) {
                    EditState::Pending => overview.pending(target),
                    EditState::Empty => continue,
                    EditState::Applied => {
                        let Ok(Some(comparison)) = self.sheet.compare(id, policy) else {
                            continue;
                        };
                        let deviation = match field {
                            Field::Price => comparison.price().and_then(|v| v.deviation()),
                            Field::Stock => comparison.stock().and_then(|v| v.deviation()),
                        };
                        overview.include(target, deviation);
                    }
                }
            }
        }
        overview.controls(ui, catalogue);
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        id: CommodityId,
        name: &str,
    ) -> Descriptions {
        let mut descriptions = Descriptions::default();
        let scope = ui.make_persistent_id(id);
        ui.scope_builder(egui::UiBuilder::new().scope_id(scope), |ui| {
            let inputs = self.inputs.amounts.entry(id).or_default();
            for field in [Field::Price, Field::Stock] {
                let scope = egui::UiBuilder::new().scope_id(ui.make_persistent_id(field));
                ui.scope_builder(scope, |ui| {
                    let ((target, issue), source) = match field {
                        Field::Price => (
                            inputs.edit_price(ui, catalogue, self.sheet, id, name),
                            self.sheet.price(id).and_then(|v| v.source()),
                        ),
                        Field::Stock => (
                            inputs.edit_stock(ui, catalogue, self.sheet, id, name),
                            self.sheet.stock(id).and_then(|v| v.source()),
                        ),
                    };
                    if let Some(issue) = issue {
                        issue.show(ui, catalogue, self.theme, Some(id));
                    }
                    let jumped = self.inputs.overview.visit(&target, Target(id, field));
                    self.evidence.show(ui, catalogue, &target, source, field);
                    if jumped {
                        crate::group_overview::reveal(ui, &target);
                    }
                    if matches!(
                        inputs.state(self.sheet, Target(id, field)),
                        EditState::Applied
                    ) {
                        let comparison = self
                            .reviewer
                            .and_then(|policy| self.sheet.compare(id, policy).ok().flatten());
                        let text =
                            show_comparison(ui, catalogue, &target, field, comparison, self.theme);
                        *descriptions.field(field) = source.zip(text);
                    }
                });
            }
        });
        descriptions
    }
}

pub(crate) fn source(comparison: Option<&ShopComparison>) -> Message {
    match comparison.and_then(ShopComparison::source) {
        Some(PriorReferenceSource::AcceptedLocal) => Message::ReviewAcceptedSource,
        Some(PriorReferenceSource::Uex) | None => Message::ManualReference,
    }
}

pub(crate) fn show_comparison(
    ui: &mut Ui,
    catalogue: &Catalogue,
    target: &egui::Response,
    field: Field,
    comparison: Option<&ShopComparison>,
    theme: Theme,
) -> Option<String> {
    let source = source(comparison);
    match (
        field,
        comparison.and_then(ShopComparison::price),
        comparison.and_then(ShopComparison::stock),
    ) {
        (Field::Price, Some(price), _) => {
            manual_review_details::price_comparison(ui, source, price, catalogue, theme);
            describe(target, || {
                manual_review_text::price_description(source, price, catalogue)
            })
        }
        (Field::Stock, _, Some(stock)) => {
            manual_review_details::stock_comparison(ui, source, stock, catalogue, theme);
            describe(target, || {
                manual_review_text::stock_description(source, stock, catalogue)
            })
        }
        (Field::Price, None, _) | (Field::Stock, _, None) => {
            let unavailable = catalogue.label(Message::ReviewGroupUnavailable);
            ui.label(unavailable);
            describe(target, || unavailable.to_owned())
        }
    }
}

fn describe(target: &egui::Response, make_text: impl FnOnce() -> String) -> Option<String> {
    target.ctx.accesskit_node_builder(target.id, |node| {
        let text = make_text();
        node.set_description(text.as_str());
        text
    })
}

type Edit = (egui::Response, Option<manual_input::Issue>);

enum EditState {
    Pending,
    Empty,
    Applied,
}

impl EditState {
    fn of<T: std::str::FromStr + PartialEq>(input: &DecimalInput, value: Option<T>) -> Self {
        match (value.is_some(), input.matches(value)) {
            (_, false) => Self::Pending,
            (false, true) => Self::Empty,
            (true, true) => Self::Applied,
        }
    }
}

impl Amounts {
    fn state(&self, sheet: &ShopWorksheet, Target(id, field): Target) -> EditState {
        match field {
            Field::Price => EditState::of(&self.price, sheet.price(id).map(|v| v.value())),
            Field::Stock => EditState::of(&self.stock, sheet.stock(id).map(|v| v.value())),
        }
    }

    fn edit_price(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        sheet: &mut ShopWorksheet,
        id: CommodityId,
        name: &str,
    ) -> Edit {
        let saved = sheet.price(id).as_ref().map(ShopValue::value);
        let input = manual_input::numeric_field(
            ui,
            &mut self.price,
            || saved,
            catalogue,
            "working-price",
            NumericUnit::AuecPerScu,
            catalogue.group_good(Message::ReviewWorkingPrice, name),
        );
        let issue = input.validate(
            ui,
            manual_frame::price(&self.price),
            Message::ManualInvalidPrice,
            |value| {
                if saved == value || sheet.correct_price(id, value) {
                    self.price = DecimalInput::new(value);
                    ui.ctx().request_repaint();
                }
            },
        );
        (input.response, issue)
    }

    fn edit_stock(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        sheet: &mut ShopWorksheet,
        id: CommodityId,
        name: &str,
    ) -> Edit {
        let saved = sheet.stock(id).as_ref().map(ShopValue::value);
        let input = manual_input::numeric_field(
            ui,
            &mut self.stock,
            || saved,
            catalogue,
            "working-stock",
            NumericUnit::Scu,
            catalogue.group_good(Message::ReviewWorkingStock, name),
        );
        let issue = input.validate(
            ui,
            self.stock.parsed(),
            Message::ManualInvalidStock,
            |value| {
                if saved == value || sheet.correct_stock(id, value) {
                    self.stock = DecimalInput::new(value);
                    ui.ctx().request_repaint();
                }
            },
        );
        (input.response, issue)
    }
}
