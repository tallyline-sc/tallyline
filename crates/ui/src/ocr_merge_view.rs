// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparison of working fields and explicit merge decisions.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_browser::Rows;
use crate::ocr_merge::{Comparison, Merge};
use crate::ocr_navigation::{CANDIDATES, navigation};
use crate::{attachment_controls, control_focus};
use egui::{Ui, UiBuilder};
use tallyline_egui::TypeStyle;
use tallyline_reporting::api::model::ReportId;
use tallyline_workflows::api::model::OcrDraftError;

pub(super) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    ids: &[ReportId],
    draft: &tallyline_workflows::api::model::OcrDraft,
    rows: &mut Rows,
) {
    if ids.len() < 2 {
        return;
    }
    let current = draft.id;
    let enabled = !rows.age.pending()
        && !rows.age.editing
        && !rows.correction.active()
        && !rows.age.expired(draft);
    let expanded = rows.merge.is_some();
    let label = if expanded {
        Message::HomeOcrMergeClose
    } else {
        Message::HomeOcrMergeOpen
    };
    let id = ui.make_persistent_id((Message::HomeOcrMergeOpen, current.0));
    if attachment_controls::disclosure(ui, id, catalogue.label(label).to_owned(), expanded) {
        rows.merge = (!expanded).then(Merge::default);
        ui.ctx().request_repaint();
    }
    let Some(merge) = &mut rows.merge else {
        return;
    };
    ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeOcrMergeScope)));
    if navigation(
        ui,
        catalogue,
        &mut merge.candidate,
        ids.len() - 1,
        CANDIDATES,
    ) {
        merge.state = Comparison::Idle;
    }
    let Some(other) = ids
        .iter()
        .copied()
        .filter(|id| *id != current)
        .nth(merge.candidate.index)
    else {
        return;
    };
    let label = catalogue.report_number(Message::HomeOcrMergeAsk, other);
    let response = ui
        .scope_builder(UiBuilder::new().scope_id(id.with(other.0)), |ui| {
            ui.add(egui::Button::new(tallyline_egui::button_text(label)).wrap())
        })
        .inner;
    control_focus::retain(ui, &response);
    if response.clicked() && !matches!(merge.state, Comparison::Queued(_) | Comparison::Waiting(..))
    {
        merge.state = Comparison::Queued(other);
        crate::shell::wake_up(ui.ctx());
    }
    match &mut merge.state {
        Comparison::Idle => {}
        Comparison::Queued(_) | Comparison::Waiting(..) => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrLoading);
        }
        Comparison::Ineligible => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrCombineInvalid);
        }
        Comparison::Failed(error) => {
            let key = match error {
                OcrDraftError::Grouping => Message::HomeOcrMergeGrouping,
                OcrDraftError::Conflict => Message::HomeOcrMergeChanged,
                OcrDraftError::Evidence(_)
                | OcrDraftError::Invalid
                | OcrDraftError::Unavailable => Message::HomeOcrMergeUnavailable,
            };
            attachment_controls::status(ui, catalogue, key);
        }
        Comparison::Ready(combine, cursor, order) => {
            if combine.editing() {
                crate::ocr_difference::details(ui, catalogue, combine.plan.pair(), cursor);
                combine.choose(ui, catalogue, cursor.index);
                crate::ocr_order_view::show(ui, catalogue, order);
            }
            let _ = combine.confirm(
                ui,
                catalogue,
                enabled
                    && !matches!(
                        order,
                        crate::ocr_merge::Order::Queued | crate::ocr_merge::Order::Waiting(_)
                    ),
            );
        }
    }
}
