// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard review of exact prices and explicit inventory statuses.

use crate::api::Catalogue;
use crate::api::model::{
    ManualReviewAction, ManualReviewCommand, ManualReviewState, ReviewDirection,
};
use crate::catalogue::Message;
use crate::manual_review_details;
use tallyline_egui::TypeStyle;
use tallyline_reporting::api::model::ReviewField;
use tallyline_shared_kernel::api::model::CommodityId;

/// Draws committed manual assessments and returns explicit focus or confirmation intent.
/// Confirmation intent must pass through the user-requested confirmation dialog before dispatch.
pub fn show_manual_review(
    ui: &mut egui::Ui,
    state: &mut ManualReviewState,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) -> Option<ManualReviewCommand> {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::ReviewTitle)));
    if state.updating() {
        ui.label(catalogue.label(Message::ReviewUpdating));
    }
    let Some(review) = state.review().cloned() else {
        ui.label(catalogue.label(Message::ReviewPending));
        return None;
    };
    let summary = review.summary();
    ui.label(format!(
        "{} {} · {} {} · {} {} · {} {}",
        summary.major,
        catalogue.label(Message::ReviewMajorCount),
        summary.minor,
        catalogue.label(Message::ReviewMinorCount),
        summary.needs_confirmation,
        catalogue.label(Message::ReviewRequiredCount),
        summary.unreviewed,
        catalogue.label(Message::ReviewUnreviewedCount)
    ));
    ui.label(catalogue.label(Message::ReviewScope));
    let active = ui.is_enabled() && ui.memory(|memory| memory.allows_interaction(ui.layer_id()));
    let mut direction = ui.input(|input| {
        (active && input.key_pressed(egui::Key::F8)).then_some(if input.modifiers.shift {
            ReviewDirection::Previous
        } else {
            ReviewDirection::Next
        })
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                summary.needs_confirmation > 0,
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReviewPrevious),
                )),
            )
            .clicked()
        {
            direction = Some(ReviewDirection::Previous);
        }
        if ui
            .add_enabled(
                summary.needs_confirmation > 0,
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReviewNext),
                )),
            )
            .clicked()
        {
            direction = Some(ReviewDirection::Next);
        }
    });
    let can_continue = ui.is_enabled()
        && ui.input(|input| input.focused)
        && ui.memory(|memory| memory.focused().is_none());
    let mut command = if let Some(direction) = direction {
        state.cancel_continuation();
        state.navigate(direction)
    } else if can_continue {
        state.continue_review()
    } else {
        state.cancel_continuation();
        None
    };
    let focus = command.as_ref().and_then(|command| match command.action {
        ManualReviewAction::Focus(field) => Some(field),
        ManualReviewAction::Reassess | ManualReviewAction::Confirm(_) => None,
    });
    for row in review.report().rows() {
        if let Some(assessment) = review
            .prices()
            .iter()
            .find(|assessment| assessment.row() == row.id())
        {
            ui.push_id(("price-review", row.id().0), |ui| {
                ui.separator();
                ui.label(TypeStyle::NUMERALS_STRONG.text(format!(
                    "{} {}: {}",
                    catalogue.label(Message::ReviewPrice),
                    row.commodity().0,
                    row.price()
                        .map(|value| crate::number_text::price(value, catalogue))
                        .unwrap_or_default()
                )));
                manual_review_details::price_details(ui, &review, *assessment, catalogue, theme);
                decision(
                    ui,
                    state,
                    Decision {
                        field: ReviewField::Price(row.id()),
                        commodity: row.commodity(),
                        approved: row.price_confirmation().is_some(),
                        revoked: row.price_confirmation_revoked(),
                        unreviewed: row.price_unreviewed(),
                    },
                    focus,
                    catalogue,
                    &mut command,
                );
            });
        }
        if let Some(assessment) = review
            .stocks()
            .iter()
            .find(|assessment| assessment.row() == row.id())
        {
            ui.push_id(("stock-review", row.id().0), |ui| {
                ui.separator();
                ui.label(TypeStyle::NUMERALS_STRONG.text(format!(
                    "{} {}: {} {}",
                    catalogue.label(Message::ReviewStock),
                    row.commodity().0,
                    row.stock()
                        .map(|value| crate::number_text::quantity(value, catalogue))
                        .unwrap_or_default(),
                    catalogue.label(Message::ReviewScu)
                )));
                manual_review_details::stock_details(ui, &review, *assessment, catalogue, theme);
                decision(
                    ui,
                    state,
                    Decision {
                        field: ReviewField::Stock(row.id()),
                        commodity: row.commodity(),
                        approved: row.stock_confirmation().is_some(),
                        revoked: row.stock_confirmation_revoked(),
                        unreviewed: row.stock_unreviewed(),
                    },
                    focus,
                    catalogue,
                    &mut command,
                );
            });
        }
        if let Some(assessment) = review
            .statuses()
            .iter()
            .find(|assessment| assessment.row() == row.id())
        {
            ui.push_id(("status-review", row.id().0), |ui| {
                ui.separator();
                ui.label(format!(
                    "{} {}: {}",
                    catalogue.label(Message::ReviewStatus),
                    row.commodity().0,
                    row.status()
                        .map(|status| status.to_string())
                        .unwrap_or_default()
                ));
                manual_review_details::status_details(ui, &review, *assessment, catalogue, theme);
                decision(
                    ui,
                    state,
                    Decision {
                        field: ReviewField::Status(row.id()),
                        commodity: row.commodity(),
                        approved: row.status_confirmation().is_some(),
                        revoked: row.status_confirmation_revoked(),
                        unreviewed: row.status_unreviewed(),
                    },
                    focus,
                    catalogue,
                    &mut command,
                );
            });
        }
    }
    command
}

struct Decision {
    field: ReviewField,
    commodity: CommodityId,
    approved: bool,
    revoked: bool,
    unreviewed: bool,
}
fn decision(
    ui: &mut egui::Ui,
    state: &mut ManualReviewState,
    decision: Decision,
    focus: Option<ReviewField>,
    catalogue: &Catalogue,
    command: &mut Option<ManualReviewCommand>,
) {
    let Decision {
        field,
        commodity,
        approved,
        revoked,
        unreviewed,
    } = decision;
    if unreviewed {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            tallyline_egui::Icon::Unreviewed.paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(16.0)),
                ui.visuals().text_color(),
            );
            ui.label(catalogue.label(Message::ReviewUnreviewed));
        });
    }
    if revoked {
        ui.label(catalogue.label(Message::ReviewRevoked));
    }
    if approved {
        ui.label(catalogue.label(Message::ReviewConfirmed));
    }
    if state.needs_confirmation(field) {
        let Some(report) = state.review().map(|review| review.report().id()) else {
            return;
        };
        let (key, message) = match field {
            ReviewField::Price(_) => (Message::ReviewConfirmPrice, Message::ReviewNewPrice),
            ReviewField::Status(_) => (Message::ReviewConfirmStatus, Message::ReviewNewStatus),
            ReviewField::Stock(_) => (Message::ReviewConfirmStock, Message::ReviewNewStock),
        };
        if state.announce(field) {
            let id = egui::Id::unique(("manual-required", report.0, message, field.row().0));
            ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                let text = catalogue.manual_commodity(message, commodity);
                let notice = ui.add(
                    egui::Label::new(TypeStyle::BODY_STRONG.text(text))
                        .selectable(false)
                        .wrap(),
                );
                ui.ctx().accesskit_node_builder(notice.id, |node| {
                    node.set_live(egui::accesskit::Live::Polite)
                });
            });
        } else {
            ui.label(TypeStyle::BODY_STRONG.text(catalogue.label(Message::ReviewRequired)));
        }
        let response = ui
            .scope_builder(
                egui::UiBuilder::new().scope_id(egui::Id::unique((
                    "manual-review-action",
                    report.0,
                    key,
                    field.row().0,
                ))),
                |ui| {
                    ui.button(tallyline_egui::button_text(format!(
                        "{} {}",
                        catalogue.label(key),
                        commodity.0
                    )))
                },
            )
            .inner;
        if focus == Some(field) {
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
        if response.clicked() {
            response.request_focus();
            *command = state.confirm(field);
        } else if response.gained_focus() && command.is_none() {
            *command = state.focus(field);
        }
    }
}
