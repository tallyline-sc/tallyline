// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved assortment counts and row findings with optional local display names.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::catalogue::Message;
use crate::ocr_browser::Rows;
use crate::ocr_comparison::Review;
use crate::ocr_navigation::{Cursor, FINDINGS, navigation};
use egui::Ui;
use tallyline_egui::{Icon, Theme};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{CatalogueComparison, OcrDraft};

fn summary(catalogue: &Catalogue, comparison: &CatalogueComparison) -> String {
    match comparison {
        CatalogueComparison::Compared {
            unobserved,
            unlisted,
        } => catalogue.gap(Message::HomeOcrAssortment, unobserved.len(), unlisted.len()),
        CatalogueComparison::EmptySide { unlisted } => {
            catalogue.numbered(Message::HomeOcrEmptySide, unlisted.len())
        }
        CatalogueComparison::NoReference
        | CatalogueComparison::SideConflict
        | CatalogueComparison::LimitExceeded => {
            catalogue.label(Message::HomeOcrNoCatalogue).to_owned()
        }
    }
}

fn label(catalogue: &Catalogue, review: &Review, message: Message, id: CommodityId) -> String {
    let name = crate::group_review::commodity_label(id, review.name(id));
    catalogue.group_good(message, &name)
}

pub(super) fn show(ui: &mut Ui, catalogue: &Catalogue, draft: &OcrDraft, rows: &mut Rows) {
    const PER_PAGE: usize = 5;
    let comparison = &draft.findings.catalogue;
    ui.label(summary(catalogue, comparison));
    let expanded = rows.findings_page.is_some();
    let key = if expanded {
        Message::HomeOcrHideFindings
    } else {
        Message::HomeOcrFindings
    };
    if attachment_controls::disclosure(
        ui,
        ui.make_persistent_id((Message::HomeOcrFindings, draft.id.0)),
        catalogue.label(key).to_owned(),
        expanded,
    ) {
        rows.findings_page = (!expanded).then(Cursor::default);
        ui.ctx().request_repaint();
    }
    let Some(page) = &mut rows.findings_page else {
        return;
    };
    let mut pages = rows.hints.chunks(PER_PAGE);
    navigation(ui, catalogue, page, pages.len(), FINDINGS);
    if let Some(hints) = pages.nth(page.index) {
        for hint in hints {
            hint.show(ui, catalogue, |message, id| {
                label(catalogue, &rows.review, message, *id)
            });
        }
    }
}

pub(super) fn heading(
    ui: &mut Ui,
    catalogue: &Catalogue,
    draft: &OcrDraft,
    review: &Review,
    id: CommodityId,
    theme: Theme,
) -> String {
    let name = review.name(id);
    let title = name.map_or_else(
        || catalogue.manual_commodity(Message::HomeOcrCommodity, id),
        |name| catalogue.shop_candidate(name, id),
    );
    ui.strong(&title);
    let unlisted = match &draft.findings.catalogue {
        CatalogueComparison::Compared { unlisted, .. }
        | CatalogueComparison::EmptySide { unlisted } => unlisted.as_slice(),
        CatalogueComparison::NoReference
        | CatalogueComparison::SideConflict
        | CatalogueComparison::LimitExceeded => &[],
    };
    let Some(finding) = unlisted.iter().find(|item| item.commodity() == id) else {
        return title;
    };
    let reason = label(catalogue, review, crate::group_hints::reason(*finding), id);
    let warning = catalogue.group_good(Message::HomeOcrSideFinding, &reason);
    crate::status_line::announce(
        ui,
        &warning,
        Icon::ConfirmReading.symbol(),
        "caution-fg",
        theme,
    );
    warning
}
