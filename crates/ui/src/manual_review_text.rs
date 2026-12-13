// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised comparisons shared by review, confirmation and accessible price fields.

use crate::api::Catalogue;
use crate::api::model::ManualEditor;
use crate::catalogue::Message;
use crate::{manual_age, number_text};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::model::{
    Deviation, ManualReview, PriceAssessment, PriceReferenceSource, Report, ReportRow,
};
use tallyline_shared_kernel::api::model::{Delta, RowId};

pub(crate) fn describe_prices(
    ui: &egui::Ui,
    editor: &ManualEditor,
    report: &Report,
    snapshot: &ReferenceSnapshot,
    fields: &[(&ReportRow, egui::Id)],
    catalogue: &Catalogue,
) {
    if fields.is_empty() || editor.busy || editor.review.updating() {
        return;
    }
    let Some(review) = editor.review() else {
        return;
    };
    if review.report() != report || !editor.review.reference_matches(snapshot) {
        return;
    }
    for &(row, field) in fields {
        if let Some(assessment) = review.prices().iter().find(|value| value.row() == row.id()) {
            let text = price_description(*assessment, row, review, catalogue);
            ui.ctx()
                .accesskit_node_builder(field, |node| node.set_description(text));
        }
    }
}

pub(crate) fn terminal_source(review: &ManualReview, row: RowId) -> Message {
    if review.accepted_reference(row).is_some() {
        Message::ReviewAcceptedSource
    } else {
        Message::ManualReference
    }
}

fn price_description(
    assessment: PriceAssessment,
    row: &ReportRow,
    review: &ManualReview,
    catalogue: &Catalogue,
) -> String {
    let mut text = price_comparison(assessment, review, catalogue);
    for (present, message) in [
        (row.price_unreviewed(), Message::ReviewUnreviewed),
        (row.price_confirmation_revoked(), Message::ReviewRevoked),
        (row.price_confirmation().is_some(), Message::ReviewConfirmed),
        (row.price_needs_confirmation(), Message::ReviewRequired),
    ] {
        if present {
            text.push_str(" · ");
            text.push_str(catalogue.label(message));
        }
    }
    text
}

fn price_comparison(
    assessment: PriceAssessment,
    review: &ManualReview,
    catalogue: &Catalogue,
) -> String {
    let Some(value) = assessment.reference() else {
        return catalogue.label(Message::ManualNoReference).to_owned();
    };
    let price = number_text::price(value, catalogue);
    let mut text = if assessment.reference_source() == Some(PriceReferenceSource::CommodityAverage)
    {
        format!("{}: {price}", catalogue.label(Message::ReviewAverage))
    } else {
        terminal_text(
            terminal_source(review, assessment.row()),
            price,
            assessment.reference_age_millis(),
            catalogue,
        )
    };
    if assessment.reference_outdated() {
        text.push_str(" · ");
        text.push_str(catalogue.label(Message::ReviewOutdated));
    }
    let label = match assessment.display_deviation() {
        Some(Deviation::Major) => Some(Message::ReviewMajor),
        Some(Deviation::Minor) => Some(Message::ReviewMinor),
        Some(Deviation::NoReference) => Some(Message::ReviewNoTerminal),
        Some(Deviation::Equal) => None,
        None => Some(Message::ReviewPrecisionUnavailable),
    };
    if let Some(label) = label {
        text.push_str(" · ");
        text.push_str(catalogue.label(label));
    }
    if assessment.display_deviation() != Some(Deviation::NoReference)
        && let Some(delta) = assessment.difference()
    {
        text.push_str(" · ");
        text.push_str(&difference_text(
            delta,
            catalogue.label(Message::ReviewPerScu),
            catalogue,
        ));
    }
    text
}

pub(crate) fn terminal_text(
    source: Message,
    value: impl std::fmt::Display,
    millis: Option<u128>,
    catalogue: &Catalogue,
) -> String {
    let age = millis.map_or_else(
        || catalogue.label(Message::ReviewUnavailable).to_owned(),
        |millis| manual_age::format(millis / 1_000, catalogue),
    );
    format!(
        "{}: {value} · {}: {age}",
        catalogue.label(source),
        catalogue.label(Message::ReviewAge)
    )
}

pub(crate) fn difference_text(delta: Delta, unit: &str, catalogue: &Catalogue) -> String {
    let percent = match delta.percentage_text() {
        Ok(Some(percent)) => number_text::percentage(&percent, catalogue),
        Ok(None) => catalogue
            .label(Message::ReviewPercentageUnavailable)
            .to_owned(),
        Err(_) => catalogue
            .label(Message::ReviewPrecisionUnavailable)
            .to_owned(),
    };
    format!(
        "{}: {} {unit} · {percent}",
        catalogue.label(Message::ReviewDifference),
        number_text::difference(delta, catalogue)
    )
}
