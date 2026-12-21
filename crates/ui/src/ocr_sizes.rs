// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selected card sizes and the independent local reference.

use super::{Check, Review};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::manual_review_details;
use crate::ocr_panels::{self, Jump, Preview};
use crate::shop_fields::Field;
use crate::{manual_cargo, number_text, ocr_reading};
use egui::Ui;
use tallyline_egui::Theme;
use tallyline_reporting::api::model::Deviation;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrDraft, ReadingCheck};

impl Review {
    pub(crate) fn sizes(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        draft: &OcrDraft,
        id: CommodityId,
        theme: Theme,
        preview: &mut Preview,
    ) -> Option<Jump> {
        let mut jump = None;
        if let Some(source) = draft.choices.get(&id).and_then(|row| row.sizes) {
            let (origin, link) = ocr_panels::origin(catalogue, draft, source);
            let (Some(sizes), Some(link)) = (draft.selected_sizes(id), link) else {
                crate::attachment_controls::status(ui, catalogue, Message::HomeOcrError);
                return None;
            };
            let values = number_text::container_sizes(sizes.iter().copied());
            let text = catalogue.selected_sizes(id, &values, &origin);
            let scope = ui.make_persistent_id((draft.id.0, id.0, Message::HomeOcrSelectedSizes));
            let response = ui
                .scope_builder(egui::UiBuilder::new().scope_id(scope), |ui| {
                    ui.add(egui::Button::new(tallyline_egui::button_text(&text)).wrap())
                })
                .inner;
            let (mut text, bounds) =
                ocr_reading::show(ui, catalogue, theme, &response, ReadingCheck::Unassessed);
            if let Check::Ready(result, _) = &self.check
                && let Some(level) = result.values.get(&id).and_then(|row| row.sizes())
            {
                self.overview.visit_sizes(&response, id);
                if let Some(label) = mark(ui, catalogue, theme, level) {
                    text.push_str(" · ");
                    text.push_str(label);
                }
            }
            crate::control_focus::retain_with(ui, &response, bounds);
            if let Some(limit) = self
                .snapshot()
                .and_then(|snapshot| snapshot.terminal(draft.key.terminal()))
                .and_then(|terminal| terminal.exceeded_container_limit(sizes))
            {
                let (warning, _) = ocr_reading::size_warning(ui, catalogue, theme, limit);
                text.push_str(" · ");
                text.push_str(&warning);
            }
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(text));
            jump = preview.inspect(ui, catalogue, &response, Some(&link), Field::Sizes);
        } else {
            manual_cargo::omitted(ui, id, Message::HomeOcrSizesOmitted, catalogue, theme);
        }
        let Some(snapshot) = self.snapshot() else {
            return jump;
        };
        let prior = snapshot.cargo_reference(draft.key.terminal(), id, draft.key.side());
        manual_cargo::reference(
            ui,
            id,
            prior,
            self.observed_at,
            snapshot.effective_staleness(None),
            catalogue,
            theme,
        );
        jump
    }
}

fn mark<'a>(
    ui: &mut Ui,
    catalogue: &'a Catalogue,
    theme: Theme,
    level: Deviation,
) -> Option<&'a str> {
    let label = match level {
        Deviation::NoReference => {
            let text = catalogue.label(Message::ManualNoReference);
            manual_review_details::no_reference(ui, text, theme);
            text
        }
        Deviation::Equal => return None,
        Deviation::Minor | Deviation::Major => {
            manual_review_details::marking(ui, Some(level), catalogue, theme);
            catalogue.label(if level == Deviation::Major {
                Message::ReviewMajor
            } else {
                Message::ReviewMinor
            })
        }
    };
    Some(label)
}
