// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved readings link to their original card on a verified masked page.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use crate::ocr_panels::{Jump, Link, Preview, origin};
use crate::shop_fields::Field;
use crate::{number_text, ocr_reading};
use egui::Ui;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrChoices, OcrDraft, OcrField, ReadingCheck};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Working {
    Price,
    Stock,
    Status,
}

impl Working {
    pub(crate) fn amount(self) -> Option<crate::group_evidence::Field> {
        use crate::group_evidence::Field;
        match self {
            Self::Price => Some(Field::Price),
            Self::Stock => Some(Field::Stock),
            Self::Status => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Target(pub(crate) CommodityId, pub(crate) Working);

pub(crate) struct RowReview<'a> {
    pub(crate) id: CommodityId,
    pub(crate) theme: tallyline_egui::Theme,
    pub(crate) identity: &'a str,
    pub(crate) review: &'a mut crate::ocr_comparison::Review,
    pub(crate) age: &'a crate::ocr_browser::AgeEditor,
    pub(crate) correction: &'a mut crate::ocr_browser::Correction,
}

pub(crate) struct Reading<'a> {
    pub(crate) kind: Working,
    pub(crate) response: egui::Response,
    pub(crate) link: Option<Link<'a>>,
}

pub(crate) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    draft: &OcrDraft,
    choices: &OcrChoices,
    preview: &mut Preview,
    review: &mut RowReview<'_>,
) -> Option<Jump> {
    let price = field(
        ui,
        catalogue,
        draft,
        choices.price,
        Working::Price,
        review,
        number_text::price,
    );
    if let Some(jump) = review.confirm(ui, catalogue, draft, preview, &price) {
        return Some(jump);
    }
    let stock = field(
        ui,
        catalogue,
        draft,
        choices.stock,
        Working::Stock,
        review,
        number_text::quantity,
    );
    if let Some(jump) = review.confirm(ui, catalogue, draft, preview, &stock) {
        return Some(jump);
    }
    if let Some(status) = choices.status_field() {
        let label = review.review.status_label(draft, status.value);
        let status = field(
            ui,
            catalogue,
            draft,
            Some(status),
            Working::Status,
            review,
            |_, _| label,
        );
        if status.response.has_focus() {
            preview.clear_detail();
        }
        if let Some(jump) = review.confirm(ui, catalogue, draft, preview, &status) {
            return Some(jump);
        }
    }
    for (reading, field) in [(&price, Field::Price), (&stock, Field::Quantity)] {
        if let Some(jump) = preview.inspect(
            ui,
            catalogue,
            &reading.response,
            reading.link.as_ref(),
            field,
        ) {
            return Some(jump);
        }
    }
    None
}

fn field<'a, T>(
    ui: &mut Ui,
    catalogue: &Catalogue,
    draft: &'a OcrDraft,
    choice: Option<OcrField<T>>,
    kind: Working,
    review: &mut RowReview<'_>,
    format: impl FnOnce(T, &Catalogue) -> String,
) -> Reading<'a> {
    let check = ReadingCheck::working(choice.as_ref());
    let (display, source) = match choice {
        Some(field) => (Ok(format(field.value, catalogue)), field.source),
        None => (Err(Message::HomeOcrUnset), None),
    };
    let (origin, link) = match source {
        Some(source) => {
            let (label, link) = origin(catalogue, draft, source);
            (Some(label), link)
        }
        None => (None, None),
    };
    let (value, issue) = match kind {
        Working::Price => (Message::ReviewCardPrice, Message::ReviewCardPriceIssue),
        Working::Stock => (Message::ReviewCardStock, Message::ReviewCardStockIssue),
        Working::Status => (Message::ReviewCardStatus, Message::ReviewCardStatusIssue),
    };
    let text = catalogue.card_field(value, issue, display);
    let scope = ui.make_persistent_id((draft.id.0, review.id.0, value));
    let response = ui
        .scope_builder(egui::UiBuilder::new().scope_id(scope), |ui| {
            let response = if link.is_some() {
                ui.add(egui::Button::new(tallyline_egui::button_text(&text)).wrap())
            } else {
                ocr_reading::label(ui, text)
            };
            let source_rect = origin.as_deref().map(|label| ui.label(label).rect);
            let (mut text, evidence) =
                ocr_reading::show(ui, catalogue, review.theme, &response, check);
            let bounds = source_rect.map_or(evidence, |rect| {
                let both = rect.union(evidence);
                if both.union(response.rect).height() <= ui.clip_rect().height() {
                    both
                } else {
                    rect
                }
            });
            if let Some(origin) = origin {
                text.push_str(" · ");
                text.push_str(&origin);
            }
            if check != ReadingCheck::Unset
                && let Some(description) = review.review.field(
                    ui,
                    catalogue,
                    &response,
                    Target(review.id, kind),
                    review.theme,
                )
            {
                text.push_str(" · ");
                text.push_str(&description);
            }
            text.push_str(" · ");
            text.push_str(review.identity);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(text));
            if review.age.expired(draft)
                && let Some(amount) = kind.amount()
            {
                review.correction.restore_focus(ui, amount, &response);
            }
            control_focus::retain_with(ui, &response, bounds);
            response
        })
        .inner;
    Reading {
        kind,
        response,
        link,
    }
}
