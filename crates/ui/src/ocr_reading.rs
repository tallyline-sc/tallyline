// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recognition state on a saved amount, independent of the reference comparison.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::shop_fields::Field;
use crate::status_line;
use egui::{Rect, Response, Stroke, StrokeKind, Ui};
use tallyline_egui::{Icon, Theme};
use tallyline_workflows::api::model::{OcrCard, OriginalReading, ReadingCheck};

const BORDER: f32 = 2.0;

pub(crate) fn size_warning(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    limit: std::num::NonZeroU32,
) -> (String, Rect) {
    let text = catalogue.numbered(Message::HomeOcrSizeLimit, limit);
    let warning = status_line::show(
        ui,
        &text,
        Icon::ConfirmReading.symbol(),
        "caution-fg",
        theme,
    );
    (text, warning.rect)
}

pub(crate) fn label(ui: &mut Ui, text: String) -> Response {
    let frame = egui::Frame::NONE
        .inner_margin(ui.spacing().button_padding)
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(tallyline_egui::TypeStyle::BODY.text(text))
                    .wrap()
                    .sense(egui::Sense::focusable_noninteractive()),
            )
        });
    frame.inner.with_new_rect(frame.response.rect)
}

pub(crate) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    field: &Response,
    check: ReadingCheck,
) -> (String, Rect) {
    let (message, icon, tone, border) = match check {
        ReadingCheck::Entered => (
            Message::HomeOcrTyped,
            Icon::UserEntered,
            "user-entered-fg",
            None,
        ),
        ReadingCheck::Unassessed => (
            Message::HomeOcrUnassessed,
            Icon::ConfirmReading,
            "confidence-confirm-fg",
            Some("confidence-confirm-border"),
        ),
        ReadingCheck::Select => (
            Message::HomeOcrAlternatives,
            Icon::SelectReading,
            "confidence-select-fg",
            Some("confidence-select-border"),
        ),
        ReadingCheck::ZeroPrice => (
            Message::HomeOcrZeroPrice,
            Icon::CorrectValue,
            "confidence-correct-fg",
            Some("confidence-correct-border"),
        ),
        ReadingCheck::Correct => (
            Message::HomeOcrReadError,
            Icon::CorrectValue,
            "confidence-correct-fg",
            Some("confidence-correct-border"),
        ),
        ReadingCheck::Unset => (
            Message::HomeOcrCorrection,
            Icon::CorrectValue,
            "confidence-correct-fg",
            Some("confidence-correct-border"),
        ),
    };
    let radius = ui.visuals().widgets.inactive.corner_radius;
    if field.has_focus()
        && let Some(focus) = theme.palette().color("focus-ring")
    {
        ui.painter().rect_stroke(
            field.rect,
            radius,
            Stroke::new(BORDER, focus),
            StrokeKind::Inside,
        );
    }
    if let Some(colour) = border.and_then(|token| theme.palette().color(token)) {
        ui.painter().rect_stroke(
            field.rect.shrink(BORDER),
            radius,
            Stroke::new(BORDER, colour),
            StrokeKind::Inside,
        );
    }
    let text = catalogue.label(message);
    let status = status_line::show(ui, text, icon.symbol(), tone, theme);
    (text.to_owned(), status.rect)
}

pub(crate) struct Original {
    theme: Theme,
    price: Details,
    stock: Details,
    exceeded_limit: Option<std::num::NonZeroU32>,
}

struct Details {
    check: ReadingCheck,
    amounts: String,
    regions: Vec<String>,
}

impl Original {
    pub(crate) fn new(
        card: &OcrCard,
        catalogue: &Catalogue,
        theme: Theme,
        exceeded_limit: Option<std::num::NonZeroU32>,
    ) -> Self {
        Self {
            theme,
            exceeded_limit,
            price: details(
                card.price_check(),
                card.row.price.regions.len(),
                catalogue,
                crate::number_text::price,
            ),
            stock: details(
                card.stock_check(),
                card.row.quantity.regions.len(),
                catalogue,
                crate::number_text::quantity,
            ),
        }
    }

    fn details(&self, field: Field) -> Option<&Details> {
        match field {
            Field::Price => Some(&self.price),
            Field::Quantity => Some(&self.stock),
            Field::Sizes | Field::Commodity => None,
        }
    }

    pub(crate) fn regions(&self, field: Field) -> &[String] {
        self.details(field)
            .map_or(&[], |value| value.regions.as_slice())
    }

    pub(crate) fn hint(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        response: &Response,
        field: Field,
    ) -> Rect {
        if field == Field::Sizes
            && let Some(limit) = self.exceeded_limit
        {
            let (text, rect) = size_warning(ui, catalogue, self.theme, limit);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(text));
            return rect;
        }
        let Some(details) = self.details(field) else {
            return response.rect;
        };
        let (mut text, mut bounds) = show(ui, catalogue, self.theme, response, details.check);
        if !details.amounts.is_empty() {
            bounds = bounds.union(ui.add(egui::Label::new(&details.amounts).wrap()).rect);
            text.push(' ');
            text.push_str(&details.amounts);
        }
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(text));
        bounds
    }
}

fn details<T: Copy>(
    reading: OriginalReading<T>,
    count: usize,
    catalogue: &Catalogue,
    format: fn(T, &Catalogue) -> String,
) -> Details {
    let mut regions = Vec::new();
    let mut amounts = String::new();
    if !reading.alternatives.is_empty() {
        amounts.push_str(catalogue.label(Message::HomeOcrPossible));
        amounts.push(' ');
        if count > 1 {
            regions = (0..count)
                .map(|index| catalogue.gap(Message::HomeOcrArea, index + 1, count))
                .collect();
            for area in reading.areas {
                if let Some(label) = regions.get_mut(area.index) {
                    label.push_str(" · ");
                    label.push_str(&format(area.value, catalogue));
                }
            }
            amounts.push_str(&regions.join("\n"));
        } else {
            for (index, amount) in reading.alternatives.into_iter().enumerate() {
                if index > 0 {
                    amounts.push_str(" · ");
                }
                amounts.push_str(&format(amount, catalogue));
            }
        }
    }
    Details {
        check: reading.check,
        amounts,
        regions,
    }
}
