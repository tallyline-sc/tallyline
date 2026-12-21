// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A displayed comparison and the decision sent to the local worker.

use super::Context;
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_fields::{Target, Working as Field};
use crate::{manual_review_details, number_text};
use tallyline_reporting::api::model::{
    Deviation, PriceAssessment, StatusAssessment, StockAssessment,
};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, ShopComparison};

#[derive(Clone, Copy)]
pub(super) enum Assessment {
    Price(PriceAssessment<CommodityId>),
    Stock(StockAssessment<CommodityId>),
    Status(StatusAssessment<CommodityId>),
}

impl Target {
    pub(crate) fn approval_failure(self, catalogue: &Catalogue) -> String {
        let message = match self.1 {
            Field::Price => Message::ReviewSaveFailed,
            Field::Stock => Message::ReviewStockSaveFailed,
            Field::Status => Message::ReviewStatusSaveFailed,
        };
        catalogue.manual_commodity(message, self.0)
    }

    pub(super) fn confirmed(self, draft: &OcrDraft, row: &ShopComparison) -> bool {
        match self.1 {
            Field::Price => draft.price_confirmed(self.0, row),
            Field::Status => draft.status_confirmed(self.0, row),
            Field::Stock => draft.stock_confirmed(self.0, row),
        }
    }

    pub(super) fn major(self, row: &ShopComparison) -> Option<Assessment> {
        match self.1 {
            Field::Price => row
                .price()
                .filter(|item| item.deviation() == Some(Deviation::Major))
                .map(Assessment::Price),
            Field::Status => row
                .status()
                .filter(|item| item.deviation() == Deviation::Major)
                .map(Assessment::Status),
            Field::Stock => row
                .stock()
                .filter(|item| item.deviation() == Some(Deviation::Major))
                .map(Assessment::Stock),
        }
    }

    pub(super) fn exact_value(
        self,
        draft: &OcrDraft,
        catalogue: &Catalogue,
    ) -> Option<(Message, String)> {
        let choices = draft.choices.get(&self.0)?;
        let (subject, value, unit) = match self.1 {
            Field::Price => (
                Message::ReviewPrice,
                number_text::price(choices.price?.value, catalogue),
                Message::ReviewPerScu,
            ),
            Field::Status => {
                return Some((
                    Message::ReviewStatus,
                    format!(
                        "{} {}",
                        catalogue.label(Message::ReviewStatusValue),
                        choices.status?
                    ),
                ));
            }
            Field::Stock => (
                Message::ReviewStock,
                number_text::quantity(choices.stock?.value, catalogue),
                Message::ReviewScu,
            ),
        };
        Some((subject, format!("{} {}", value, catalogue.label(unit))))
    }
}

impl Assessment {
    pub(super) fn comparison(
        self,
        ui: &mut egui::Ui,
        source: Message,
        catalogue: &Catalogue,
        theme: tallyline_egui::Theme,
    ) {
        match self {
            Self::Price(price) => {
                manual_review_details::price_comparison(ui, source, price, catalogue, theme)
            }
            Self::Status(status) => {
                manual_review_details::status_comparison(ui, source, status, catalogue, theme)
            }
            Self::Stock(stock) => {
                manual_review_details::stock_comparison(ui, source, stock, catalogue, theme)
            }
        }
    }
}

pub(crate) struct Approval {
    pub(super) shown: Assessment,
    pub(super) context: Context,
}

impl Approval {
    pub(crate) fn target(&self) -> Target {
        match self.shown {
            Assessment::Price(price) => Target(price.row(), Field::Price),
            Assessment::Status(status) => Target(status.row(), Field::Status),
            Assessment::Stock(stock) => Target(stock.row(), Field::Stock),
        }
    }

    pub(crate) fn decision(&self) -> OcrDecision<'_> {
        let policy = &self.context.policy;
        let snapshot = &self.context.snapshot;
        match &self.shown {
            Assessment::Price(shown) => OcrDecision::ConfirmPrice {
                shown,
                policy,
                snapshot,
            },
            Assessment::Status(shown) => OcrDecision::ConfirmStatus {
                shown,
                policy,
                snapshot,
            },
            Assessment::Stock(shown) => OcrDecision::ConfirmStock {
                shown,
                policy,
                snapshot,
            },
        }
    }
}
