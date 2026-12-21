// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Joint track coverage with each original page number.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::catalogue::Message;
use crate::group_hints;
use crate::ocr_merge::Order;
use crate::ocr_navigation::{ORDER, navigation};
use egui::Ui;
use tallyline_egui::TypeStyle;
use tallyline_workflows::api::model::{ScrollCoverage, ScrollGap};

pub(super) fn show(ui: &mut Ui, catalogue: &Catalogue, order: &mut Order) {
    ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeOcrOrderScope)));
    let check = Message::HomeOcrOrderCheck;
    let busy = matches!(order, Order::Queued | Order::Waiting(_));
    if attachment_controls::button(ui, catalogue, check, check, !busy).clicked() {
        *order = Order::Queued;
        crate::shell::wake_up(ui.ctx());
    }
    let (result, cursor) = match order {
        Order::Idle => return,
        Order::Queued | Order::Waiting(_) => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrLoading);
            return;
        }
        Order::Failed => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrOrderFailed);
            return;
        }
        Order::Ready(result, cursor) => (result, cursor),
    };
    let summary = match result.coverage() {
        ScrollCoverage::Complete => Message::HomeOcrOrderClear,
        ScrollCoverage::Unknown => Message::HomeOcrOrderUnknown,
        ScrollCoverage::Gaps(_) => Message::HomeOcrOrderGaps,
    };
    attachment_controls::status(ui, catalogue, summary);
    let pages = result.pages();
    navigation(ui, catalogue, cursor, pages.len(), ORDER);
    let Some(page) = pages.get(cursor.index) else {
        return;
    };
    let address = catalogue.numbered(Message::HomeOcrOrderSource, page.number());
    let label = catalogue.draft_label(Message::HomeDraft, page.report(), &address);
    crate::diagnostics::status(ui, &label);
    if !page.measured() {
        attachment_controls::status(ui, catalogue, Message::HomeOcrOrderMissing);
    }
    if let ScrollCoverage::Gaps(gaps) = result.coverage() {
        let adjacent = gaps.iter().filter(|gap| match gap {
            ScrollGap::Before(id) | ScrollGap::After(id) => *id == page.capture(),
            ScrollGap::Between(a, b) => *a == page.capture() || *b == page.capture(),
        });
        let position = |id| pages.iter().position(|p| p.capture() == id).map(|i| i + 1);
        for gap in adjacent {
            let Some(hint) = group_hints::gap_hint::<()>(gap, position) else {
                attachment_controls::status(ui, catalogue, Message::HomeOcrOrderFailed);
                return;
            };
            hint.show(ui, catalogue, |key, ()| catalogue.label(key).to_owned());
        }
    }
}
