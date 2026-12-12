// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard entry with aged UEX references beside empty manual inputs.

use crate::api::{Catalogue, ShellState};
use crate::manual_frame::ManualFrame;
use crate::{manual_frame, number_text};
use std::collections::BTreeMap;
use tallyline_reference_data::api::model::{PriorValues, ReferenceSnapshot};
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::Report;
use tallyline_shared_kernel::api::model::{CommodityId, TradeSide};

const FIELD_WIDTH: f32 = 130.0;

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    mut actions: Vec<ManualEdit>,
    theme: tallyline_egui::Theme,
) {
    let Some(report) = state.manual().selected().cloned() else {
        return;
    };
    ui.separator();
    ui.label(format!(
        "{} {}",
        catalogue.text("reference.version"),
        report
            .game_version()
            .unwrap_or(catalogue.text("reference.no_version"))
    ));
    ui.label(format!(
        "{} {}",
        catalogue.text("manual.observed"),
        crate::attachment_views::format_time(report.observed_at())
    ));
    let terminal = state.manual().terminal.unwrap_or(report.key().terminal());
    let side = state.manual().side.unwrap_or(report.key().side());
    let priors = snapshot.terminal_priors(terminal);
    let names = snapshot
        .commodities("")
        .into_iter()
        .map(|commodity| (commodity.id(), commodity.name()))
        .collect();
    let references: BTreeMap<_, _> = priors
        .into_iter()
        .flat_map(|priors| priors.rows())
        .filter(|prior| prior.side() == side)
        .map(|prior| {
            let age = state
                .references()
                .age_seconds(prior.provenance().modified_at);
            (prior.commodity(), (prior.values(), age))
        })
        .collect();
    if let Some(commodity) = commodity_search(
        ui,
        &mut state.manual_mut().commodity_query,
        catalogue,
        snapshot,
        &report,
        &names,
        references.keys().copied(),
    ) {
        actions.push(ManualEdit::AddCommodity(commodity));
    }
    let mut frame = ManualFrame::new(actions);
    if field(
        ui,
        &mut state.manual_mut().faction_affinity,
        catalogue.text("manual.affinity").to_owned(),
    ) {
        match manual_frame::optional(&state.manual().faction_affinity) {
            Ok(value) => frame.edits.push(ManualEdit::FactionAffinity(value)),
            Err(()) => frame.invalid = true,
        }
    }
    ui.label(catalogue.text("manual.affinity_help"));
    for row in &mut state.manual_mut().rows {
        ui.push_id(row.id.0, |ui| {
            ui.separator();
            ui.label(name(&names, row.commodity, catalogue));
            if let Some((values, age)) = references.get(&row.commodity) {
                ui.label(prior_text(values, *age, catalogue));
                let takeover = ui.button(tallyline_egui::button_text(
                    catalogue.text("manual.takeover"),
                ));
                crate::control_focus::reveal(ui, &takeover);
                if takeover.clicked() {
                    frame.actions.push(ManualEdit::TakeOver(row.id));
                }
            } else {
                crate::manual_review_details::no_reference(
                    ui,
                    catalogue.text("manual.no_reference"),
                    theme,
                );
            }
            ui.horizontal_wrapped(|ui| {
                if numeric_field(
                    ui,
                    &mut row.price,
                    tallyline_egui::NumericUnit::AuecPerScu,
                    format!("{} {}", catalogue.text("manual.price_for"), row.commodity.0),
                ) {
                    match manual_frame::optional(&row.price) {
                        Ok(value) => frame.edits.push(ManualEdit::Price(row.id, value)),
                        Err(()) => frame.invalid = true,
                    }
                }
                if numeric_field(
                    ui,
                    &mut row.stock,
                    tallyline_egui::NumericUnit::Scu,
                    format!("{} {}", catalogue.text("manual.scu_for"), row.commodity.0),
                ) {
                    match manual_frame::optional(&row.stock) {
                        Ok(value) => frame.edits.push(ManualEdit::Stock(row.id, value)),
                        Err(()) => frame.invalid = true,
                    }
                }
                if field(
                    ui,
                    &mut row.status,
                    format!(
                        "{} {}",
                        catalogue.text("manual.status_for"),
                        row.commodity.0
                    ),
                ) {
                    match manual_frame::optional(&row.status) {
                        Ok(value) => frame.edits.push(ManualEdit::Status(row.id, value)),
                        Err(()) => frame.invalid = true,
                    }
                }
            });
        });
    }
    frame.finish(
        state.manual_mut(),
        &report,
        snapshot,
        catalogue.text("manual.invalid"),
    );
    if let Some(levels) = snapshot.status_levels() {
        let levels = match side {
            TradeSide::Buy => &levels.buy,
            TradeSide::Sell => &levels.sell,
        };
        ui.label(
            levels
                .iter()
                .map(|level| format!("{}: {}", level.code, level.name))
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
}

fn prior_text(values: &PriorValues, age: Option<u128>, catalogue: &Catalogue) -> String {
    let age = age.map_or_else(
        || catalogue.text("reference.age_unknown").to_owned(),
        |seconds| {
            format!(
                "{} {}",
                catalogue.text("reference.age"),
                crate::manual_age::format(seconds, catalogue)
            )
        },
    );
    let status = values.status.map_or_else(
        || catalogue.text("review.unavailable").to_owned(),
        |status| status.to_string(),
    );
    format!(
        "{}: {} {} · {} {} · {} {status} · {age}",
        catalogue.text("manual.reference"),
        number_text::price(values.price),
        catalogue.text("review.per_scu"),
        number_text::quantity(values.stock),
        catalogue.text("review.scu"),
        catalogue.text("review.status_value"),
    )
}

fn commodity_search(
    ui: &mut egui::Ui,
    query: &mut String,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    report: &Report,
    names: &BTreeMap<CommodityId, &str>,
    suggestions: impl Iterator<Item = CommodityId>,
) -> Option<CommodityId> {
    let label = ui.label(catalogue.text("manual.add_search"));
    let response = ui
        .add(egui::TextEdit::singleline(query).id_salt("manual-commodity"))
        .labelled_by(label.id);
    if response.gained_focus() {
        ui.scroll_to_rect(label.rect.union(response.rect), None);
    }
    let query = query.trim();
    let mut selected = None;
    let mut available = false;
    let mut show_choice = |id| {
        if report.rows().iter().any(|row| row.commodity() == id) {
            return;
        }
        available = true;
        let response = ui.button(tallyline_egui::button_text(format!(
            "{} {}",
            catalogue.text("manual.add"),
            name(names, id, catalogue)
        )));
        crate::control_focus::reveal(ui, &response);
        if response.clicked() {
            selected = Some(id);
        }
    };
    if query.is_empty() {
        suggestions.for_each(show_choice);
    } else {
        let matches = snapshot.commodities(query);
        for commodity in &matches {
            show_choice(commodity.id());
        }
        if !available {
            ui.label(catalogue.text(if matches.is_empty() {
                "manual.commodity_no_matches"
            } else {
                "manual.commodity_in_draft"
            }));
        }
    }
    selected
}

fn name(
    names: &BTreeMap<CommodityId, &str>,
    commodity: CommodityId,
    catalogue: &Catalogue,
) -> String {
    let id = catalogue.text("reference.id");
    match names.get(&commodity) {
        Some(name) => format!("{name} · {id} {}", commodity.0),
        None => format!("{id} {}", commodity.0),
    }
}

fn field(ui: &mut egui::Ui, input: &mut String, label: String) -> bool {
    ui.allocate_ui_with_layout(
        egui::vec2(FIELD_WIDTH, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.label(&label);
            let response = ui.add(
                egui::TextEdit::singleline(input)
                    .desired_width(FIELD_WIDTH)
                    .id_salt(&label),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &label));
            crate::control_focus::reveal(ui, &response);
            response.lost_focus() && ui.is_enabled()
        },
    )
    .inner
}
fn numeric_field(
    ui: &mut egui::Ui,
    input: &mut String,
    unit: tallyline_egui::NumericUnit,
    label: String,
) -> bool {
    let response = ui.add(tallyline_egui::NumericField {
        id_salt: &label,
        label: &label,
        value: input,
        unit,
    });
    crate::control_focus::reveal(ui, &response);
    response.lost_focus() && ui.is_enabled()
}
