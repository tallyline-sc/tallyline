// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive screenshot review for a single checked group.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::group_evidence::Evidence;
use crate::group_hints::{self, Hint};
use crate::group_inputs::{Editor, Inputs};
use crate::group_readings::Readings;
use std::collections::{HashMap, HashSet};
use tallyline_egui::TypeStyle;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::model::ReportRow;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{
    CargoContext, CargoProposals, GroupReview, SelectedShop, ShopWorksheet,
};

/// Localisable, read-only hints for a fixed group of screenshots.
#[derive(Debug)]
pub struct GroupReviewPanel {
    possibly_incomplete: bool,
    hints: Vec<Hint<String>>,
    readings: Vec<Readings>,
}

impl GroupReviewPanel {
    /// Prepares the panel only if the assessment still matches the supplied context.
    #[must_use]
    pub fn new(review: &CargoProposals<'_>, context: &CargoContext<'_>) -> Option<Self> {
        let group = review.group(context)?;
        let entered = context
            .draft
            .rows()
            .iter()
            .map(ReportRow::commodity)
            .collect();
        Some(Self::prepare(
            group,
            context.snapshot,
            &entered,
            group_hints::coverage(group.findings(), group.pages().iter().copied())?,
        ))
    }

    fn for_queue(
        group: &GroupReview,
        snapshot: &ReferenceSnapshot,
        pages: &[&SelectedShop],
    ) -> Option<Self> {
        let mut hints = Vec::new();
        for (index, id) in group.pages().iter().enumerate() {
            let source = pages
                .iter()
                .map(|page| page.source())
                .find(|source| source.capture() == *id)?;
            hints.push(Hint::Image(index + 1, source.number()));
        }
        hints.extend(group_hints::coverage(
            group.findings(),
            group.pages().iter().copied(),
        )?);
        Some(Self::prepare(group, snapshot, &HashSet::new(), hints))
    }

    fn prepare(
        group: &GroupReview,
        snapshot: &ReferenceSnapshot,
        entered: &HashSet<CommodityId>,
        mut hints: Vec<Hint<String>>,
    ) -> Self {
        let names: HashMap<_, _> = snapshot
            .commodities("")
            .into_iter()
            .map(|commodity| (commodity.id(), commodity.name()))
            .collect();
        let label = |id| commodity_label(id, names.get(&id).copied());
        group_hints::add(
            &mut hints,
            group.findings(),
            entered,
            label,
            Some(Message::ReviewGroupUnavailable),
        );
        let readings = group
            .observations()
            .iter()
            .map(|observation| Readings::new(observation, label))
            .collect();
        Self {
            possibly_incomplete: group.possibly_incomplete(),
            hints,
            readings,
        }
    }
}

pub(crate) fn commodity_label(id: CommodityId, name: Option<&str>) -> String {
    name.map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| id.0.to_string(), |name| format!("{name} ({})", id.0))
}

/// Draws a fixed comparison without offering edits or confirmation actions.
pub fn show_group_review(ui: &mut egui::Ui, catalogue: &Catalogue, panel: &GroupReviewPanel) {
    show(ui, catalogue, panel, None);
}

/// Queue review and independent working values, held only for the current comparison.
#[derive(Debug)]
pub struct QueueReview {
    panel: GroupReviewPanel,
    sheet: ShopWorksheet,
}

impl QueueReview {
    pub(crate) fn worksheet(&self) -> &ShopWorksheet {
        &self.sheet
    }

    pub(crate) fn new(
        sheet: ShopWorksheet,
        snapshot: &ReferenceSnapshot,
        pages: &[&SelectedShop],
    ) -> Option<Self> {
        let panel = GroupReviewPanel::for_queue(sheet.review(), snapshot, pages)?;
        Some(Self { panel, sheet })
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        catalogue: &Catalogue,
        inputs: &mut Inputs,
        evidence: &mut Evidence,
        reviewer: Option<&tallyline_reporting::api::ManualReviewer>,
        theme: tallyline_egui::Theme,
    ) {
        show(
            ui,
            catalogue,
            &self.panel,
            Some(Editor {
                sheet: &mut self.sheet,
                evidence,
                inputs,
                reviewer,
                theme,
            }),
        );
    }
}

fn show(
    ui: &mut egui::Ui,
    catalogue: &Catalogue,
    panel: &GroupReviewPanel,
    mut sheet: Option<Editor<'_>>,
) {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::ReviewGroupTitle)));
    if panel.possibly_incomplete {
        ui.strong(catalogue.label(Message::ReviewGroupIncomplete));
    }
    ui.label(catalogue.label(if sheet.is_some() {
        Message::ReviewWorksheetHelp
    } else {
        Message::ReviewGroupScope
    }));
    if let Some(editor) = sheet.as_mut() {
        let commodities = panel.readings.iter().filter_map(Readings::commodity);
        editor.overview(ui, catalogue, commodities);
    }
    for hint in &panel.hints {
        hint.show(ui, catalogue, |message, name| {
            catalogue.group_good(message, name)
        });
    }
    if !panel.readings.is_empty() {
        ui.separator();
        ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::ReviewCardHeading)));
        for reading in &panel.readings {
            reading.show(ui, catalogue, sheet.as_mut());
        }
    }
}
