// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised comparisons shared by review, confirmation and accessible manual fields.

use crate::api::Catalogue;
use crate::api::model::ManualEditor;
use crate::catalogue::Message;
use crate::manual_decision::Decision;
use crate::{manual_age, number_text};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::model::{
    Deviation, ManualReview, PriceAssessment, PriceReferenceSource, Report, ReviewField,
    StatusAssessment, StockAssessment,
};
use tallyline_shared_kernel::api::model::{Delta, RowId};

pub(crate) fn describe_fields(
    ui: &egui::Ui,
    editor: &ManualEditor,
    report: &Report,
    snapshot: &ReferenceSnapshot,
    fields: &[(Decision, egui::Id)],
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
    for (decision, id) in fields {
        let Some(mut text) = comparison(review, decision.field, catalogue) else {
            continue;
        };
        for (present, message) in [
            (decision.unreviewed, Message::ReviewUnreviewed),
            (decision.revoked, Message::ReviewRevoked),
            (decision.approved, Message::ReviewConfirmed),
            (
                editor.review.needs_confirmation(decision.field),
                Message::ReviewRequired,
            ),
        ] {
            if present {
                text.push_str(" · ");
                text.push_str(catalogue.label(message));
            }
        }
        ui.ctx()
            .accesskit_node_builder(*id, |node| node.set_description(text));
    }
}

pub(crate) fn terminal_source(review: &ManualReview, row: RowId) -> Message {
    if review.accepted_reference(row).is_some() {
        Message::ReviewAcceptedSource
    } else {
        Message::ManualReference
    }
}

fn comparison(review: &ManualReview, field: ReviewField, catalogue: &Catalogue) -> Option<String> {
    let source = terminal_source(review, field.row());
    Some(match field {
        ReviewField::Price(id) => {
            let price = review.prices().iter().find(|value| value.row() == id)?;
            price_description(source, *price, catalogue)
        }
        ReviewField::Stock(id) => {
            let stock = review.stocks().iter().find(|value| value.row() == id)?;
            stock_description(source, *stock, catalogue)
        }
        ReviewField::Status(id) => {
            let status = review.statuses().iter().find(|value| value.row() == id)?;
            status_description(source, *status, catalogue)
        }
    })
}

pub(crate) fn status_description<Id: Copy>(
    source: Message,
    status: StatusAssessment<Id>,
    catalogue: &Catalogue,
) -> String {
    let Some(value) = status.reference() else {
        return catalogue.label(Message::ManualNoReference).to_owned();
    };
    describe(
        terminal_text(source, value, status.reference_age_millis(), catalogue),
        status.reference_outdated(),
        Some(status.display_deviation()),
        None,
        catalogue,
    )
}

pub(crate) fn price_description<Id: Copy>(
    source: Message,
    price: PriceAssessment<Id>,
    catalogue: &Catalogue,
) -> String {
    let Some(value) = price.reference() else {
        return catalogue.label(Message::ManualNoReference).to_owned();
    };
    let value = number_text::price(value, catalogue);
    let text = if price.reference_source() == Some(PriceReferenceSource::CommodityAverage) {
        format!("{}: {value}", catalogue.label(Message::ReviewAverage))
    } else {
        terminal_text(source, value, price.reference_age_millis(), catalogue)
    };
    describe(
        text,
        price.reference_outdated(),
        price.display_deviation(),
        price
            .difference()
            .map(|delta| (delta, Message::ReviewPerScu)),
        catalogue,
    )
}

pub(crate) fn stock_description<Id: Copy>(
    source: Message,
    stock: StockAssessment<Id>,
    catalogue: &Catalogue,
) -> String {
    let Some(value) = stock.reference() else {
        return catalogue.label(Message::ManualNoReference).to_owned();
    };
    describe(
        terminal_text(
            source,
            number_text::quantity(value, catalogue),
            stock.reference_age_millis(),
            catalogue,
        ),
        stock.reference_outdated(),
        stock.display_deviation(),
        stock.difference().map(|delta| (delta, Message::ReviewScu)),
        catalogue,
    )
}

fn describe(
    mut text: String,
    outdated: bool,
    deviation: Option<Deviation>,
    difference: Option<(Delta, Message)>,
    catalogue: &Catalogue,
) -> String {
    if outdated {
        text.push_str(" · ");
        text.push_str(catalogue.label(Message::ReviewOutdated));
    }
    let label = match deviation {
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
    if deviation != Some(Deviation::NoReference)
        && let Some((delta, unit)) = difference
    {
        text.push_str(" · ");
        text.push_str(&difference_text(delta, catalogue.label(unit), catalogue));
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
