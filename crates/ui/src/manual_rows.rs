// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard entry with aged UEX references beside empty manual inputs.

use crate::api::model::ManualEditor;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::manual_decision::Decision;
use crate::manual_frame::ManualFrame;
use crate::{manual_age, manual_cargo, manual_frame, manual_input, number_text};
use std::collections::BTreeMap;
use tallyline_egui::NumericUnit;
use tallyline_reference_data::api::model::{PriorValues, ReferenceSnapshot};
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::Report;
use tallyline_shared_kernel::api::model::CommodityId;

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    mut actions: Vec<ManualEdit>,
    theme: tallyline_egui::Theme,
) -> bool {
    let Some(report) = state.manual().selected().cloned() else {
        return false;
    };
    ui.separator();
    ui.label(format!(
        "{} {}",
        catalogue.label(Message::ReferenceVersion),
        report
            .game_version()
            .unwrap_or(catalogue.label(Message::ReferenceNoVersion))
    ));
    ui.label(format!(
        "{} {}",
        catalogue.label(Message::ManualObserved),
        crate::attachment_views::format_time(report.observed_at(), catalogue)
    ));
    let terminal = state.manual().terminal.unwrap_or(report.key().terminal());
    let side = state.manual().side.unwrap_or(report.key().side());
    let codes = snapshot
        .status_levels()
        .map(|levels| levels.for_side(side))
        .unwrap_or_default();
    let status_error = if codes.is_empty() {
        Message::ManualStatusUnavailable
    } else {
        Message::ManualInvalidStatus
    };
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
        state.manual_mut(),
        catalogue,
        snapshot,
        &report,
        &names,
        references.keys().copied(),
    ) {
        actions.push(ManualEdit::AddCommodity(commodity));
    }
    if state.manual().busy {
        ui.disable();
    }
    let mut frame = ManualFrame::new(actions);
    let affinity = manual_input::field(
        ui,
        &mut state.manual_mut().faction_affinity,
        || report.faction_affinity(),
        "manual-affinity",
        catalogue.label(Message::ManualAffinity).to_owned(),
    );
    if let Some(issue) = affinity.record(
        ui,
        &mut frame,
        manual_frame::optional(&state.manual().faction_affinity).map(ManualEdit::FactionAffinity),
        Message::ManualInvalidAffinity,
    ) {
        issue.show(ui, catalogue, theme, None);
    }
    ui.label(catalogue.label(Message::ManualAffinityHelp));
    let observed_at = state.references().observed_at();
    let staleness = snapshot.effective_staleness(None);
    let cargo = snapshot.cargo_references(terminal, side);
    let mut fields = Vec::new();
    for row in &mut state.manual_mut().rows {
        let stored = report.rows().iter().find(|saved| saved.id() == row.id);
        ui.push_id(row.id.0, |ui| {
            ui.separator();
            ui.label(name(&names, row.commodity, catalogue));
            if let Some((values, age)) = references.get(&row.commodity) {
                ui.label(prior_text(values, *age, catalogue));
                let takeover = ui.button(tallyline_egui::button_text(
                    catalogue.manual_commodity(Message::ManualTakeoverCommodity, row.commodity),
                ));
                crate::control_focus::reveal(ui, &takeover);
                if takeover.clicked() {
                    frame.actions.push(ManualEdit::TakeOver(row.id));
                }
            } else {
                crate::manual_review_details::no_reference(
                    ui,
                    catalogue.label(Message::ManualNoUexReference),
                    theme,
                );
            }
            let issues = ui
                .horizontal_wrapped(|ui| {
                    let price = manual_input::numeric_field(
                        ui,
                        &mut row.price,
                        || stored.and_then(|saved| saved.price()),
                        catalogue,
                        "manual-price",
                        NumericUnit::AuecPerScu,
                        format!(
                            "{} {}",
                            catalogue.label(Message::ManualPriceFor),
                            row.commodity.0
                        ),
                    );
                    let stock = manual_input::numeric_field(
                        ui,
                        &mut row.stock,
                        || stored.and_then(|saved| saved.stock()),
                        catalogue,
                        "manual-stock",
                        NumericUnit::Scu,
                        format!(
                            "{} {}",
                            catalogue.label(Message::ManualScuFor),
                            row.commodity.0
                        ),
                    );
                    let status = manual_input::field(
                        ui,
                        &mut row.status,
                        || stored.and_then(|saved| saved.status()),
                        "manual-status",
                        format!(
                            "{} {}",
                            catalogue.label(Message::ManualStatusFor),
                            row.commodity.0
                        ),
                    );
                    if let Some(saved) = stored {
                        for (input, decision) in [
                            (&price, Decision::price(saved)),
                            (&stock, Decision::stock(saved)),
                            (&status, Decision::status(saved)),
                        ] {
                            if let Some(id) = input.accessible_id(ui) {
                                fields.push((decision, id));
                            }
                        }
                    }
                    [
                        price.record(
                            ui,
                            &mut frame,
                            manual_frame::price(&row.price).map(|p| ManualEdit::Price(row.id, p)),
                            Message::ManualInvalidPrice,
                        ),
                        stock.record(
                            ui,
                            &mut frame,
                            row.stock.parsed().map(|s| ManualEdit::Stock(row.id, s)),
                            Message::ManualInvalidStock,
                        ),
                        status.record(
                            ui,
                            &mut frame,
                            manual_frame::status(
                                &row.status,
                                || stored.and_then(|saved| saved.status()),
                                snapshot,
                                side,
                            )
                            .map(|s| ManualEdit::Status(row.id, s)),
                            status_error,
                        ),
                    ]
                })
                .inner;
            for issue in issues.into_iter().flatten() {
                issue.show(ui, catalogue, theme, Some(row.commodity));
            }
            manual_cargo::omitted(
                ui,
                row.commodity,
                Message::ManualSizesOmitted,
                catalogue,
                theme,
            );
            manual_cargo::reference(
                ui,
                row.commodity,
                cargo.get(&row.commodity).copied(),
                observed_at,
                staleness,
                catalogue,
                theme,
            );
        });
    }
    let editing = frame.editing;
    if frame.finish(state.manual_mut(), &report, snapshot) {
        ui.label(catalogue.label(Message::ManualInvalid));
    }
    crate::manual_review_text::describe_fields(
        ui,
        state.manual(),
        &report,
        snapshot,
        &fields,
        catalogue,
    );
    if !codes.is_empty() {
        ui.label(
            codes
                .iter()
                .map(|level| format!("{}: {}", level.code, level.name))
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
    editing
}

fn prior_text(values: &PriorValues, age: Option<u128>, catalogue: &Catalogue) -> String {
    let age = manual_age::reference(age, catalogue);
    let status = values.status.map_or_else(
        || catalogue.label(Message::ReviewUnavailable).to_owned(),
        |status| status.to_string(),
    );
    format!(
        "{}: {} {} · {} {} · {} {status} · {age}",
        catalogue.label(Message::ManualReference),
        number_text::price(values.price, catalogue),
        catalogue.label(Message::ReviewPerScu),
        number_text::quantity(values.stock, catalogue),
        catalogue.label(Message::ReviewScu),
        catalogue.label(Message::ReviewStatusValue),
    )
}

fn commodity_search(
    ui: &mut egui::Ui,
    editor: &mut ManualEditor,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    report: &Report,
    names: &BTreeMap<CommodityId, &str>,
    suggestions: impl Iterator<Item = CommodityId>,
) -> Option<CommodityId> {
    let query = &mut editor.commodity_query;
    let label = ui.label(catalogue.label(Message::ManualAddSearch));
    let response = ui
        .add(egui::TextEdit::singleline(query).id_salt("manual-commodity"))
        .labelled_by(label.id);
    crate::control_focus::retain_labelled(ui, &response, &label);
    let query = query.trim();
    let mut selected = None;
    let mut available = false;
    let mut show_choice = |id| {
        if report.rows().iter().any(|row| row.commodity() == id) {
            return;
        }
        available = true;
        let response = ui.add_enabled(
            !editor.busy,
            egui::Button::new(tallyline_egui::button_text(format!(
                "{} {}",
                catalogue.label(Message::ManualAdd),
                name(names, id, catalogue)
            ))),
        );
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
            ui.label(catalogue.label(if matches.is_empty() {
                Message::ManualCommodityNoMatches
            } else {
                Message::ManualCommodityInDraft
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
    let id = catalogue.label(Message::ReferenceId);
    match names.get(&commodity) {
        Some(name) => format!("{name} · {id} {}", commodity.0),
        None => format!("{id} {}", commodity.0),
    }
}
