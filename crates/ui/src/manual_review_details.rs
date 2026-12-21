// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared exact reference details for review and confirmation.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::{manual_review_text, number_text};
use egui::{Color32, Sense, Shape, Stroke, Ui};
use tallyline_egui::{Chip, DeltaBadge, Icon, Theme, TypeStyle};
use tallyline_reference_data::api::model::PriceToleranceSource;
use tallyline_reporting::api::model::{
    Deviation, ManualReview, PriceAssessment, PriceReferenceSource, StatusAssessment,
    StockAssessment,
};
use tallyline_shared_kernel::api::model::Delta;

const STATE_ICON_SIZE: f32 = 20.0;
const DASH_LENGTH: f32 = 4.0;
const DASH_GAP: f32 = 2.0;
const STATE_STROKE: f32 = 2.0;

pub(crate) fn price_details(
    ui: &mut Ui,
    review: &ManualReview,
    assessment: PriceAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    price_comparison(
        ui,
        manual_review_text::terminal_source(review, assessment.row()),
        assessment,
        catalogue,
        theme,
    );
}

pub(crate) fn price_comparison<Id: Copy>(
    ui: &mut Ui,
    source: Message,
    assessment: PriceAssessment<Id>,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.label(Message::ManualNoReference), theme);
    };
    let average = assessment.reference_source() == Some(PriceReferenceSource::CommodityAverage);
    if average {
        ui.label(TypeStyle::NUMERALS.text(format!(
            "{}: {}",
            catalogue.label(Message::ReviewAverage),
            number_text::price(reference, catalogue)
        )));
    } else {
        terminal_reference(
            ui,
            source,
            number_text::price(reference, catalogue),
            assessment.reference_age_millis(),
            assessment.reference_outdated(),
            catalogue,
            theme,
        );
    }
    if assessment.display_deviation() == Some(Deviation::NoReference) {
        no_reference(ui, catalogue.label(Message::ReviewNoTerminal), theme);
    } else {
        marking(ui, assessment.display_deviation(), catalogue, theme);
        difference(
            ui,
            assessment.difference(),
            catalogue.label(Message::ReviewPerScu),
            catalogue,
        );
    }
    price_policy(ui, assessment.tolerance(), average, catalogue);
}

fn price_policy(
    ui: &mut Ui,
    tolerance: tallyline_reference_data::api::model::PriceTolerance,
    average: bool,
    catalogue: &Catalogue,
) {
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {}",
        catalogue.label(Message::ReviewTolerance),
        number_text::percentage(&tolerance.percent().get().to_string(), catalogue)
    )));
    if average {
        ui.label(catalogue.label(Message::ReviewAverageBand));
    }
    match tolerance.source() {
        PriceToleranceSource::Uex(_) => {
            ui.label(catalogue.label(Message::ReviewPolicyUex));
        }
        PriceToleranceSource::SettingsFallback(source) => {
            ui.label(TypeStyle::NUMERALS.text(format!(
                "{} {}",
                catalogue.label(Message::ReviewPolicyFallback),
                source.verified_on()
            )));
        }
    }
}

pub(crate) fn stock_details(
    ui: &mut Ui,
    review: &ManualReview,
    assessment: StockAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    stock_comparison(
        ui,
        manual_review_text::terminal_source(review, assessment.row()),
        assessment,
        catalogue,
        theme,
    );
}

pub(crate) fn stock_comparison<Id: Copy>(
    ui: &mut Ui,
    source: Message,
    assessment: StockAssessment<Id>,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.label(Message::ManualNoReference), theme);
    };
    terminal_reference(
        ui,
        source,
        number_text::quantity(reference, catalogue),
        assessment.reference_age_millis(),
        assessment.reference_outdated(),
        catalogue,
        theme,
    );
    marking(ui, assessment.display_deviation(), catalogue, theme);
    difference(
        ui,
        assessment.difference(),
        catalogue.label(Message::ReviewScu),
        catalogue,
    );
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {} {} {} {}",
        catalogue.label(Message::ReviewStockTolerance),
        number_text::percentage(
            &assessment.tolerance().percent().get().to_string(),
            catalogue
        ),
        catalogue.label(Message::ReviewAnd),
        number_text::quantity(assessment.tolerance().minimum(), catalogue),
        catalogue.label(Message::ReviewScu)
    )));
    ui.label(catalogue.label(Message::ReviewPolicyScu));
}

pub(crate) fn status_details(
    ui: &mut Ui,
    review: &ManualReview,
    assessment: StatusAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    status_comparison(
        ui,
        manual_review_text::terminal_source(review, assessment.row()),
        assessment,
        catalogue,
        theme,
    );
}

pub(crate) fn status_comparison<Id: Copy>(
    ui: &mut Ui,
    source: Message,
    assessment: StatusAssessment<Id>,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.label(Message::ManualNoReference), theme);
    };
    terminal_reference(
        ui,
        source,
        reference,
        assessment.reference_age_millis(),
        assessment.reference_outdated(),
        catalogue,
        theme,
    );
    marking(ui, Some(assessment.display_deviation()), catalogue, theme);
}

fn terminal_reference(
    ui: &mut Ui,
    source: Message,
    value: impl std::fmt::Display,
    millis: Option<u128>,
    outdated: bool,
    catalogue: &Catalogue,
    theme: Theme,
) {
    ui.label(TypeStyle::NUMERALS.text(manual_review_text::terminal_text(
        source, value, millis, catalogue,
    )));
    if outdated {
        outdated_reference(ui, catalogue, theme);
    }
}

pub(crate) fn outdated_reference(ui: &mut Ui, catalogue: &Catalogue, theme: Theme) {
    ui.horizontal_top(|ui| {
        let colour = state_icon(ui, Icon::OutdatedReference, theme, "reference-outdated-fg");
        ui.colored_label(colour, catalogue.label(Message::ReviewOutdated));
    });
}

fn difference(ui: &mut Ui, delta: Option<Delta>, unit: &str, catalogue: &Catalogue) {
    let Some(delta) = delta else {
        return;
    };
    ui.label(TypeStyle::NUMERALS.text(manual_review_text::difference_text(delta, unit, catalogue)));
}

fn state_icon(ui: &mut Ui, icon: Icon, theme: Theme, token: &str) -> Color32 {
    let colour = theme
        .palette()
        .color(token)
        .unwrap_or_else(|| ui.visuals().text_color());
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(STATE_ICON_SIZE), Sense::hover());
    icon.paint(ui.painter(), rect, colour);
    colour
}

pub(crate) fn marking(
    ui: &mut Ui,
    deviation: Option<Deviation>,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let (icon, token, label) = match deviation {
        Some(Deviation::Major) => (
            Icon::MajorDeviation,
            "deviation-major-fg",
            Message::ReviewMajor,
        ),
        Some(Deviation::Minor) => (
            Icon::MinorDeviation,
            "deviation-minor-fg",
            Message::ReviewMinor,
        ),
        Some(Deviation::Equal | Deviation::NoReference) => return,
        None => {
            ui.label(catalogue.label(Message::ReviewPrecisionUnavailable));
            return;
        }
    };
    ui.horizontal(|ui| {
        state_icon(ui, icon, theme, token);
        ui.add(DeltaBadge {
            text: catalogue.label(label),
            major: deviation == Some(Deviation::Major),
            theme,
        });
    });
}

pub(crate) fn no_reference(ui: &mut Ui, text: &str, theme: Theme) {
    ui.horizontal(|ui| {
        let foreground = state_icon(ui, Icon::NoReference, theme, "no-reference-fg");
        let palette = theme.palette();
        let rect = ui
            .add(Chip {
                text,
                foreground,
                background: palette
                    .color("no-reference-bg")
                    .unwrap_or(ui.visuals().panel_fill),
            })
            .rect;
        let border = palette.color("no-reference-border").unwrap_or(foreground);
        ui.painter().extend(Shape::dashed_line(
            &[
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
                rect.left_top(),
            ],
            Stroke::new(STATE_STROKE, border),
            DASH_LENGTH,
            DASH_GAP,
        ));
    });
}
