// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! User-requested exact-value approval within the dialog presenter.

use crate::api::model::{ManualReviewAction, ManualReviewCommand, ManualReviewState};
use crate::api::{Catalogue, DialogPresenter};
use crate::manual_review_details;
use egui::{Context, Frame, Id, Key, Modal, Modifiers, ScrollArea, Ui};
use tallyline_egui::{Theme, TypeStyle};
use tallyline_reporting::api::model::{ManualReview, ReportRow, ReviewField};

const MAX_WIDTH: f32 = 700.0;
const DIALOG_INSET: f32 = 8.0;

impl DialogPresenter {
    /// Opens a confirmation only after an explicit action on a current required decision.
    pub fn open_manual_confirmation(&mut self, state: &ManualReviewState, field: ReviewField) {
        self.manual_confirmation = state.confirm(field);
    }
    /// Reports whether the user has requested a manual value confirmation.
    #[must_use]
    pub const fn manual_confirmation_open(&self) -> bool {
        self.manual_confirmation.is_some()
    }
    /// Draws exact value and reference details before returning an explicit approval request.
    /// Evidence must be the selected Report's already redacted attachment preview.
    pub fn show_manual_confirmation(
        &mut self,
        context: &Context,
        state: &ManualReviewState,
        catalogue: &Catalogue,
        theme: Theme,
        evidence: impl FnOnce(&mut Ui),
    ) -> Option<ManualReviewCommand> {
        let request = self.manual_confirmation.take()?;
        let ManualReviewAction::Confirm(field) = request.action else {
            return None;
        };
        if !state.is_current(&request) || !state.needs_confirmation(field) {
            return None;
        }
        let review = state.review()?;
        let row = review
            .report()
            .rows()
            .iter()
            .find(|row| row.id() == field.row())?;
        let (subject, value) = exact_value(row, field, catalogue)?;
        let frame = Frame::popup(&context.global_style());
        let bounds = context.content_rect().shrink(DIALOG_INSET) - frame.total_margin();
        let modal = Modal::new(Id::unique("manual-value-confirmation"))
            .frame(frame)
            .backdrop_color(
                theme
                    .palette()
                    .color("scrim")
                    .unwrap_or(egui::Color32::BLACK),
            )
            .show(context, |ui| {
                ui.set_width(bounds.width().min(MAX_WIDTH));
                ui.set_max_height(bounds.height());
                ui.heading(TypeStyle::HEADING_2.text(catalogue.text("review.confirm_title")));
                ui.label(format!("{} {}", catalogue.text(subject), row.commodity().0));
                ui.label(TypeStyle::NUMERALS_LARGE.text(value));
                let footer = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                ScrollArea::vertical()
                    .id_salt((request.id.0, request.expected, row.id().0, subject))
                    .min_scrolled_height(0.0)
                    .max_height((ui.available_height() - footer).max(0.0))
                    .auto_shrink([false, true])
                    .animated(false)
                    .show_viewport(ui, |ui, viewport| {
                        ui.label(
                            TypeStyle::BODY_STRONG.text(catalogue.text("review.approval_scope")),
                        );
                        comparison(ui, review, field, catalogue, theme);
                        evidence(ui);
                        page_details(ui, viewport.height());
                    });
                ui.horizontal_wrapped(|ui| {
                    let approved = ui
                        .button(tallyline_egui::button_text(
                            catalogue.text("review.approve"),
                        ))
                        .clicked();
                    if ui
                        .button(tallyline_egui::button_text(catalogue.text("review.cancel")))
                        .clicked()
                    {
                        ui.close();
                    }
                    approved
                })
                .inner
            });
        if modal.inner {
            Some(request)
        } else {
            if !modal.should_close() {
                self.manual_confirmation = Some(request);
            }
            None
        }
    }
}

fn exact_value(
    row: &ReportRow,
    field: ReviewField,
    catalogue: &Catalogue,
) -> Option<(&'static str, String)> {
    Some(match field {
        ReviewField::Price(_) => (
            "review.price",
            format!(
                "{} {}",
                crate::number_text::price(row.price()?),
                catalogue.text("review.per_scu")
            ),
        ),
        ReviewField::Stock(_) => (
            "review.stock",
            format!(
                "{} {}",
                crate::number_text::quantity(row.stock()?),
                catalogue.text("review.scu")
            ),
        ),
        ReviewField::Status(_) => (
            "review.status",
            format!(
                "{} {}",
                catalogue.text("review.status_value"),
                row.status()?
            ),
        ),
    })
}

fn comparison(
    ui: &mut Ui,
    review: &ManualReview,
    field: ReviewField,
    catalogue: &Catalogue,
    theme: Theme,
) {
    match field {
        ReviewField::Price(row) => {
            if let Some(price) = review.prices().iter().find(|price| price.row() == row) {
                manual_review_details::price_details(ui, *price, catalogue, theme);
            }
        }
        ReviewField::Stock(row) => {
            if let Some(stock) = review.stocks().iter().find(|stock| stock.row() == row) {
                manual_review_details::stock_details(ui, *stock, catalogue, theme);
            }
        }
        ReviewField::Status(row) => {
            if let Some(status) = review.statuses().iter().find(|status| status.row() == row) {
                manual_review_details::status_details(ui, *status, catalogue, theme);
            }
        }
    }
}

fn page_details(ui: &Ui, height: f32) {
    if !ui.memory(|memory| memory.allows_interaction(ui.layer_id())) {
        return;
    }
    let delta = ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::PageDown) {
            -height
        } else if input.consume_key(Modifiers::NONE, Key::PageUp) {
            height
        } else {
            0.0
        }
    });
    if delta != 0.0 {
        ui.scroll_with_delta(egui::vec2(0.0, delta));
    }
}
