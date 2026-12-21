// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Working values from a saved report and another draft or queue worksheet.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_navigation::{Cursor, DIFFERENCES, navigation};
use crate::{attachment_controls, number_text};
use egui::Ui;
use tallyline_egui::TypeStyle;
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{IncomingPages, OcrDifference, OcrMergePreview};

pub(crate) trait Source: Copy + Eq {
    fn report(self) -> Option<ReportId>;
}

impl Source for ReportId {
    fn report(self) -> Option<ReportId> {
        Some(self)
    }
}

impl Source for IncomingPages {
    fn report(self) -> Option<ReportId> {
        None
    }
}

pub(crate) fn details<I: Source>(
    ui: &mut Ui,
    catalogue: &Catalogue,
    pair: &OcrMergePreview<I>,
    cursor: &mut Cursor,
) {
    ui.label(TypeStyle::BODY.text(catalogue.numbered(Message::HomeOcrMergePages, pair.pages())));
    ui.label(
        TypeStyle::BODY.text(catalogue.at_time(Message::HomeOcrMergeEarliest, pair.earliest())),
    );
    if pair.needs_version_review() {
        attachment_controls::status(ui, catalogue, Message::HomeOcrMergeVersion);
    }
    let fields = pair.differences();
    if fields.is_empty() {
        attachment_controls::status(ui, catalogue, Message::HomeOcrMergeEqual);
        return;
    }
    if fields.len() == 1 {
        let text = catalogue.page_position(Message::HomeOcrMergePosition, 1, 1);
        crate::diagnostics::status(ui, &text);
    } else {
        navigation(ui, catalogue, cursor, fields.len(), DIFFERENCES);
    }
    if let Some(field) = fields.get(cursor.index) {
        let (commodity, values) = labels(catalogue, field);
        ui.label(
            TypeStyle::BODY.text(catalogue.manual_commodity(Message::HomeOcrCommodity, commodity)),
        );
        for (report, value) in [Some(pair.current()), pair.other().report()]
            .into_iter()
            .zip(values)
        {
            let text = match report {
                Some(id) => catalogue.draft_label(Message::HomeDraft, id, &value),
                None => catalogue.shop_field(Message::QueueJoinValue, &value),
            };
            ui.label(TypeStyle::BODY.text(text));
        }
    }
}

fn labels(catalogue: &Catalogue, field: &OcrDifference) -> (CommodityId, [String; 2]) {
    let format = |message, missing, value: Option<String>| {
        catalogue.card_field(message, missing, value.ok_or(Message::HomeOcrUnset))
    };
    match field {
        OcrDifference::Price {
            commodity,
            current,
            other,
        } => (
            *commodity,
            [current, other].map(|v| {
                format(
                    Message::ReviewCardPrice,
                    Message::ReviewCardPriceIssue,
                    v.map(|price| number_text::price(price, catalogue)),
                )
            }),
        ),
        OcrDifference::Stock {
            commodity,
            current,
            other,
        } => (
            *commodity,
            [current, other].map(|v| {
                format(
                    Message::ReviewCardStock,
                    Message::ReviewCardStockIssue,
                    v.map(|quantity| number_text::quantity(quantity, catalogue)),
                )
            }),
        ),
        OcrDifference::Status {
            commodity,
            current,
            other,
        } => (
            *commodity,
            [current, other].map(|v| {
                format(
                    Message::ReviewCardStatus,
                    Message::ReviewCardStatusIssue,
                    v.map(|code| code.to_string()),
                )
            }),
        ),
        OcrDifference::Sizes {
            commodity,
            current,
            other,
        } => (
            *commodity,
            [current, other].map(|v| {
                format(
                    Message::HomeOcrMergeSizes,
                    Message::HomeOcrMergeMissing,
                    v.as_ref()
                        .map(|sizes| number_text::container_sizes(sizes.iter().copied())),
                )
            }),
        ),
    }
}
