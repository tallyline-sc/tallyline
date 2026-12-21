// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved card readings in screen order, independent of the selected working values.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_browser::Rows;
use crate::ocr_navigation::{CARDS, Cursor, navigation};
use crate::ocr_panels::Preview;
use crate::shop_fields::{Field, Row, Selection, Values};
use crate::{attachment_controls, control_focus, pending_action};
use egui::{Ui, UiBuilder, accesskit};
use tallyline_egui::Theme;
use tallyline_workflows::api::model::{OcrCard, OcrDecision, OcrDraft, OcrPanelKey, OcrSource};

pub(crate) struct Original<'a> {
    card: &'a OcrCard,
    title: String,
    values: Values<'a>,
}

pub(crate) fn show<'a>(
    ui: &mut Ui,
    catalogue: &'a Catalogue,
    rows: &mut Rows,
    preview: &mut Preview,
    draft: &'a OcrDraft,
    index: usize,
    theme: Theme,
) -> Option<Original<'a>> {
    let page = draft.pages.get(index)?;
    let cursor = &mut rows.originals;
    if page.cards.is_empty() {
        return None;
    }
    let expanded = cursor.is_some();
    let action = if expanded {
        Message::HomeOcrHideCards
    } else {
        Message::HomeOcrCards
    };
    let id = ui.make_persistent_id((Message::HomeOcrCards, page.image.origin().id));
    let trigger = attachment_controls::disclosure_response(
        ui,
        id,
        catalogue.label(action).to_owned(),
        expanded,
    );
    if trigger.clicked() {
        *cursor = (!expanded).then(Cursor::default);
        if let Preview::Ready(opened) = preview {
            opened.forget_original();
        }
        ui.ctx().request_repaint();
    }
    let focused = rows.original_focus.take();
    if rows.age.expired(draft) && focused.is_some_and(|id| ui.memory(|memory| memory.has_focus(id)))
    {
        trigger.request_focus();
        control_focus::reveal(ui, &trigger);
    }
    let cursor = cursor.as_mut()?;
    ui.label(catalogue.label(Message::HomeOcrCardScope));
    if navigation(ui, catalogue, cursor, page.cards.len(), CARDS)
        && let Preview::Ready(opened) = preview
    {
        opened.forget_original();
    }
    let card = page.cards.get(cursor.index)?;
    let Some(position) = card.index.checked_add(1) else {
        attachment_controls::status(ui, catalogue, Message::HomeOcrError);
        return None;
    };
    let title = catalogue.gap(Message::HomeOcrSource, index + 1, position);
    let limit = rows
        .review
        .snapshot()
        .and_then(|snapshot| snapshot.terminal(draft.key.terminal()))
        .and_then(|terminal| terminal.exceeded_container_limit(card.row.sizes.value.as_deref()?));
    let values = Values::original(card, catalogue, theme, limit);
    reading(ui, catalogue, id, &title, card, preview, &values);
    let key = OcrPanelKey::new(draft.id, page);
    (preview.shows(key) && !rows.age.expired(draft)).then_some(Original {
        card,
        title,
        values,
    })
}

fn reading(
    ui: &mut Ui,
    catalogue: &Catalogue,
    id: egui::Id,
    title: &str,
    card: &OcrCard,
    preview: &mut Preview,
    values: &Values<'_>,
) {
    let group = UiBuilder::new()
        .scope_id(id.with(card.index))
        .accessibility_role(accesskit::Role::Group)
        .accessibility_label(title);
    ui.scope_builder(group, |ui| {
        ui.strong(title);
        if let Preview::Ready(opened) = preview
            && opened.show_original(ui, catalogue, card, values)
        {
            return;
        }
        let id = ui.make_persistent_id(Row::Original(card.index));
        for field in Field::ALL {
            ui.scope_builder(UiBuilder::new().scope_id(id.with(field)), |ui| {
                let text = values.label(catalogue, field);
                let response = crate::ocr_reading::label(ui, text);
                let bounds = values.hint(ui, catalogue, &response, field);
                control_focus::retain_with(ui, &response, bounds);
            });
        }
    });
}

pub(crate) fn choose(
    ui: &mut Ui,
    catalogue: &Catalogue,
    rows: &mut Rows,
    draft: &OcrDraft,
    key: OcrPanelKey,
    original: Original<'_>,
    selection: &mut Option<Selection>,
) {
    let Original {
        card,
        title,
        values,
    } = original;
    let source = OcrSource {
        capture: key.capture,
        card: card.index,
    };
    let Some(id) = card.commodity() else { return };
    let Some(choices) = draft
        .choices
        .get(&id)
        .filter(|row| row.sources.contains(&source))
    else {
        return;
    };
    let mut button = |field, action, current, selected: bool, decision| {
        let locked = selected && field != Field::Sizes;
        let label = catalogue.manual_commodity(if selected { current } else { action }, id);
        let enabled = !rows.age.editing && !rows.correction.active();
        let response = ui
            .scope_builder(
                UiBuilder::new().scope_id(ui.make_persistent_id((card.index, action))),
                |ui| {
                    if locked {
                        let button = egui::Button::new(tallyline_egui::button_text(&label))
                            .wrap()
                            .selected(true)
                            .sense(egui::Sense::focusable_noninteractive());
                        let response = ui.add(button);
                        ui.ctx()
                            .accesskit_node_builder(response.id, |node| node.set_disabled());
                        response
                    } else {
                        pending_action::guarded(ui, &label, enabled, rows.age.pending())
                    }
                },
            )
            .inner;
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_description(format!("{title} · {}", values.label(catalogue, field)));
        });
        if response.has_focus() || response.clicked() {
            rows.original_focus = Some(response.id);
            if Selection::focus(selection, Row::Original(card.index), field) {
                crate::shell::wake_up(ui.ctx());
            }
        }
        control_focus::retain(ui, &response);
        if !locked
            && enabled
            && !rows.age.pending()
            && response.clicked()
            && !pending_action::repeated_activation(ui)
        {
            response.request_focus();
            rows.age.request = Some(decision);
            ui.ctx().request_repaint();
        }
    };
    if card.selectable_price().is_some() {
        button(
            Field::Price,
            Message::HomeOcrUsePrice,
            Message::HomeOcrPriceSource,
            choices.price.and_then(|field| field.source) == Some(source),
            OcrDecision::ChoosePrice(id, source),
        );
    }
    if card.selectable_stock().is_some() {
        button(
            Field::Quantity,
            Message::HomeOcrUseStock,
            Message::HomeOcrStockSource,
            choices.stock.and_then(|field| field.source) == Some(source),
            OcrDecision::ChooseStock(id, source),
        );
    }
    if card.row.sizes.value.is_some() {
        let selected = choices.sizes == Some(source);
        button(
            Field::Sizes,
            Message::HomeOcrUseSizes,
            Message::HomeOcrOmitSizes,
            selected,
            OcrDecision::ChooseSizes(id, (!selected).then_some(source)),
        );
    }
}
