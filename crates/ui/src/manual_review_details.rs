// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared exact reference details for review and confirmation.

use crate::api::Catalogue;
use crate::{manual_age, number_text};
use egui::{Color32, Sense, Shape, Stroke, Ui};
use tallyline_egui::{Chip, DeltaBadge, Icon, Theme, TypeStyle};
use tallyline_reference_data::api::model::PriceToleranceSource;
use tallyline_reporting::api::model::{
    Deviation, PriceAssessment, PriceReferenceSource, StatusAssessment, StockAssessment,
};
use tallyline_shared_kernel::api::model::Delta;

const STATE_ICON_SIZE: f32 = 20.0;
const DASH_LENGTH: f32 = 4.0;
const DASH_GAP: f32 = 2.0;
const STATE_STROKE: f32 = 2.0;

pub(crate) fn price_details(
    ui: &mut Ui,
    assessment: PriceAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.text("manual.no_reference"), theme);
    };
    let average = assessment.reference_source() == Some(PriceReferenceSource::CommodityAverage);
    if average {
        ui.label(TypeStyle::NUMERALS.text(format!(
            "{}: {}",
            catalogue.text("review.average"),
            number_text::price(reference)
        )));
        if assessment.display_deviation() == Some(Deviation::NoReference) {
            return no_reference(ui, catalogue.text("review.no_terminal"), theme);
        }
    } else {
        terminal_reference(
            ui,
            number_text::price(reference),
            assessment.reference_age_millis(),
            assessment.reference_outdated(),
            catalogue,
            theme,
        );
    }
    marking(ui, assessment.display_deviation(), catalogue, theme);
    difference(
        ui,
        assessment.difference(),
        catalogue.text("review.per_scu"),
        catalogue,
    );
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {}%",
        catalogue.text("review.tolerance"),
        assessment.tolerance().percent().get()
    )));
    if average {
        ui.label(catalogue.text("review.average_band"));
    }
    match assessment.tolerance().source() {
        PriceToleranceSource::Uex(_) => {
            ui.label(catalogue.text("review.policy_uex"));
        }
        PriceToleranceSource::SettingsFallback(source) => {
            ui.label(TypeStyle::NUMERALS.text(format!(
                "{} {}",
                catalogue.text("review.policy_fallback"),
                source.verified_on()
            )));
        }
    }
}

pub(crate) fn stock_details(
    ui: &mut Ui,
    assessment: StockAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.text("manual.no_reference"), theme);
    };
    terminal_reference(
        ui,
        number_text::quantity(reference),
        assessment.reference_age_millis(),
        assessment.reference_outdated(),
        catalogue,
        theme,
    );
    marking(ui, assessment.display_deviation(), catalogue, theme);
    difference(
        ui,
        assessment.difference(),
        catalogue.text("review.scu"),
        catalogue,
    );
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {}% {} {} {}",
        catalogue.text("review.stock_tolerance"),
        assessment.tolerance().percent().get(),
        catalogue.text("review.and"),
        number_text::quantity(assessment.tolerance().minimum()),
        catalogue.text("review.scu")
    )));
    ui.label(catalogue.text("review.policy_scu"));
}

pub(crate) fn status_details(
    ui: &mut Ui,
    assessment: StatusAssessment,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(reference) = assessment.reference() else {
        return no_reference(ui, catalogue.text("manual.no_reference"), theme);
    };
    terminal_reference(
        ui,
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
    value: impl std::fmt::Display,
    millis: Option<u128>,
    outdated: bool,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let age = millis.map_or_else(
        || catalogue.text("review.unavailable").to_owned(),
        |millis| manual_age::format(millis / 1_000, catalogue),
    );
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {value} · {}: {age}",
        catalogue.text("manual.reference"),
        catalogue.text("review.age")
    )));
    if outdated {
        ui.horizontal(|ui| {
            let colour = state_icon(ui, Icon::OutdatedReference, theme, "reference-outdated-fg");
            ui.colored_label(colour, catalogue.text("review.outdated"));
        });
    }
}

fn difference(ui: &mut Ui, delta: Option<Delta>, unit: &str, catalogue: &Catalogue) {
    let Some(delta) = delta else {
        return;
    };
    let percent = match delta.percentage_text() {
        Ok(Some(percent)) => number_text::percentage(&percent),
        Ok(None) => catalogue.text("review.percentage_unavailable").to_owned(),
        Err(_) => catalogue.text("review.precision_unavailable").to_owned(),
    };
    ui.label(TypeStyle::NUMERALS.text(format!(
        "{}: {} {unit} · {percent}",
        catalogue.text("review.difference"),
        number_text::difference(delta)
    )));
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

fn marking(ui: &mut Ui, deviation: Option<Deviation>, catalogue: &Catalogue, theme: Theme) {
    let (icon, token, label) = match deviation {
        Some(Deviation::Major) => (Icon::MajorDeviation, "deviation-major-fg", "review.major"),
        Some(Deviation::Minor) => (Icon::MinorDeviation, "deviation-minor-fg", "review.minor"),
        Some(Deviation::Equal | Deviation::NoReference) => return,
        None => {
            ui.label(catalogue.text("review.precision_unavailable"));
            return;
        }
    };
    ui.horizontal(|ui| {
        state_icon(ui, icon, theme, token);
        ui.add(DeltaBadge {
            text: catalogue.text(label),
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
