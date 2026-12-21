// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paginated inspection of saved OCR values and source positions.

#[path = "ocr_findings.rs"]
mod findings;
#[path = "ocr_merge_view.rs"]
mod merge;
#[path = "ocr_age.rs"]
mod ocr_age;
#[path = "ocr_versions.rs"]
mod versions;

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::ocr_browser::{Inspection, OcrBrowser, Rows};
use crate::ocr_fields;
use crate::ocr_navigation::{LIST, ROWS, SOURCES, navigation};
use crate::ocr_panels::{Jump, Preview};
use crate::{attachment_controls, manual_views};
use egui::{Ui, UiBuilder, accesskit};
use tallyline_egui::{Panel, TypeStyle, symbols};
use tallyline_game::api::model::CaptureInstant;
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::ObservationAgeSettings;
use tallyline_workflows::api::model::OcrDraft;

pub(crate) fn show(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let Some(list) = state.ocr.list.as_ref() else {
        return;
    };
    if list.as_ref().is_ok_and(|ids| ids.is_empty()) {
        return;
    }
    state.sync_ocr_comparison();
    let age = state.settings().observation_age();
    let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
    let title = catalogue.label(Message::HomeOcrTitle);
    ui.scope_builder(
        UiBuilder::new()
            .id_salt(Message::HomeOcrTitle)
            .accessibility_role(accesskit::Role::Region)
            .accessibility_label(title),
        |ui| {
            ui.add(Panel {
                theme,
                content: &mut |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading(TypeStyle::HEADING_2.text(title));
                    contents(ui, catalogue, &mut state.ocr, &state.captures, theme, age);
                },
            });
        },
    );
}

fn contents(
    ui: &mut Ui,
    catalogue: &Catalogue,
    browser: &mut OcrBrowser,
    captures: &crate::shell_content::CapturePanel,
    theme: tallyline_egui::Theme,
    age: ObservationAgeSettings,
) {
    let Some(Ok(ids)) = &browser.list else {
        attachment_controls::status(ui, catalogue, Message::HomeOcrListError);
        return;
    };
    if let Some(id) = browser.combined_notice {
        crate::diagnostics::status(
            ui,
            &catalogue.report_number(Message::HomeOcrCombineDone, id),
        );
    }
    if let Some(id) = browser.split_notice {
        crate::diagnostics::status(ui, &catalogue.report_number(Message::HomeOcrSplitDone, id));
    }
    let mut pages = ids.chunks(crate::shell_metrics::DRAFTS_PER_PAGE);
    let saving = matches!(&browser.inspection, Inspection::Open(_, rows, ..) if rows.age.pending() || rows.correction.active() || rows.split.pending() || rows.combining());
    if pages.len() > 1
        && ui
            .add_enabled_ui(!saving, |ui| {
                navigation(ui, catalogue, &mut browser.page, pages.len(), LIST)
            })
            .inner
    {
        browser.inspection = Inspection::Closed;
    }
    let Some(page) = pages.nth(browser.page.index) else {
        return;
    };
    let mut toggle = None;
    for &id in page {
        ui.separator();
        let selected = browser.inspection.selected() == Some(id);
        if ui
            .add_enabled_ui(!saving, |ui| draft_button(ui, catalogue, id, selected))
            .inner
        {
            toggle = Some(id);
        }
        if selected {
            let combining =
                matches!(&browser.inspection, Inspection::Open(_,rows,..) if rows.combining());
            ui.add_enabled_ui(!combining, |ui| {
                inspection(
                    ui,
                    catalogue,
                    &mut browser.inspection,
                    &mut browser.sequence,
                    captures,
                    theme,
                    age,
                );
            });
            if let Inspection::Open(draft, rows, ..) = &mut browser.inspection
                && !rows.split.open()
            {
                ui.add_enabled_ui(!combining, |ui| {
                    merge::show(ui, catalogue, ids, draft, rows)
                });
            }
        }
    }
    if let Some(id) = toggle {
        browser.toggle(id);
        ui.ctx().request_repaint();
    }
}

fn draft_button(ui: &mut Ui, catalogue: &Catalogue, id: ReportId, selected: bool) -> bool {
    let key = if selected {
        Message::HomeOcrClose
    } else {
        Message::HomeOcrOpen
    };
    let label = catalogue.report_number(key, id);
    attachment_controls::disclosure(
        ui,
        ui.make_persistent_id((Message::HomeOcrOpen, id.0)),
        label,
        selected,
    )
}

fn inspection(
    ui: &mut Ui,
    catalogue: &Catalogue,
    inspection: &mut Inspection,
    sequence: &mut crate::inspection_ticket::InspectionSequence,
    captures: &crate::shell_content::CapturePanel,
    theme: tallyline_egui::Theme,
    age: ObservationAgeSettings,
) {
    match inspection {
        Inspection::Closed => {}
        Inspection::Waiting(..) | Inspection::Queued(..) => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrLoading);
        }
        Inspection::Failed(_) => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrError);
        }
        Inspection::Open(draft, index, page, preview) => {
            header(ui, draft, catalogue, theme);
            if crate::ocr_split::show(ui, catalogue, draft, index) {
                return;
            }
            versions::show(ui, catalogue, draft, captures, theme, index);
            ocr_age::show(
                ui,
                catalogue,
                theme,
                draft,
                &mut index.age,
                age,
                index.correction.active(),
            );
            findings::show(ui, catalogue, draft, index);
            if let Some(jump) = row(ui, catalogue, draft, index, preview, theme) {
                index.originals = None;
                page.index = jump.page;
                page.focus = None;
                preview.open(sequence, jump.key, jump.detail);
                ui.ctx().request_repaint();
            }
            if draft.pages.is_empty() {
                return;
            }
            if navigation(ui, catalogue, page, draft.pages.len(), SOURCES) {
                index.originals = None;
                *preview = Preview::Closed;
            }
            if let Some(source) = draft.pages.get(page.index) {
                crate::shell_content::saved_source(ui, source, catalogue, theme);
                let key = tallyline_workflows::api::model::OcrPanelKey::new(draft.id, source);
                let number = page.index + 1;
                preview.toggle(ui, catalogue, sequence, key, number);
                let card = crate::ocr_originals::show(
                    ui, catalogue, index, preview, draft, page.index, theme,
                );
                preview.display(ui, catalogue, |ui, selection| {
                    if let Some(card) = card {
                        crate::ocr_originals::choose(
                            ui, catalogue, index, draft, key, card, selection,
                        );
                    }
                });
            }
        }
    }
}

fn header(ui: &mut Ui, draft: &OcrDraft, catalogue: &Catalogue, theme: tallyline_egui::Theme) {
    let context = manual_views::context_label(draft.key, catalogue);
    let name = catalogue.draft_label(Message::HomeDraft, draft.id, &context);
    let title = ui.label(TypeStyle::BODY.text(name));
    ui.ctx()
        .accesskit_node_builder(title.id, |node| node.set_live(accesskit::Live::Polite));
    ui.label(catalogue.at_time(Message::HomeOcrSaved, draft.created_at));
    let (CaptureInstant::Certain(time) | CaptureInstant::Uncertain(time)) = draft.observed_at;
    ui.label(catalogue.at_time(Message::HomeOcrObserved, time));
    if draft.review.earlier.is_none() && matches!(draft.observed_at, CaptureInstant::Uncertain(_)) {
        crate::status_line::show(
            ui,
            catalogue.label(Message::HomeOcrTimeCheck),
            symbols::CLOCK_QUESTION,
            "caution-fg",
            theme,
        );
    }
    ui.label(catalogue.label(Message::HomeOcrScope));
    if draft.findings.possibly_incomplete() {
        ui.strong(catalogue.label(Message::ReviewGroupIncomplete));
    }
}

fn row(
    ui: &mut Ui,
    catalogue: &Catalogue,
    draft: &OcrDraft,
    rows: &mut Rows,
    preview: &mut Preview,
    theme: tallyline_egui::Theme,
) -> Option<Jump> {
    if draft.choices.is_empty() {
        ui.label(catalogue.label(Message::HomeOcrNoRows));
        return None;
    }
    let editing = rows.correction.active();
    if !editing {
        if let Some(next) = rows.review.summary(ui, catalogue, &rows.order)
            && next != rows.cursor.index
        {
            rows.cursor.index = next;
            rows.cursor.focus = None;
            *preview = Preview::Closed;
        }
        if navigation(ui, catalogue, &mut rows.cursor, rows.order.len(), ROWS) {
            *preview = Preview::Closed;
        }
    }
    let id = *rows.order.get(rows.cursor.index)?;
    let choices = draft.choices.get(&id)?;
    let identity = findings::heading(ui, catalogue, draft, &rows.review, id, theme);
    let jump = if editing {
        None
    } else {
        ocr_fields::show(
            ui,
            catalogue,
            draft,
            choices,
            preview,
            &mut ocr_fields::RowReview {
                review: &mut rows.review,
                identity: &identity,
                age: &rows.age,
                correction: &mut rows.correction,
                id,
                theme,
            },
        )
    };
    rows.corrections(ui, catalogue, draft, id, choices, theme);
    if editing {
        return None;
    }
    rows.review
        .status_choices(ui, catalogue, draft, id, &mut rows.age);
    jump.or(rows.review.sizes(ui, catalogue, draft, id, theme, preview))
}
