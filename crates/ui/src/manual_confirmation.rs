// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! User-requested exact-value approval within the dialog presenter.

use crate::api::model::{ManualReviewAction, ManualReviewCommand, ManualReviewState};
use crate::api::{Catalogue, DialogPresenter};
use crate::catalogue::Message;
use crate::manual_review_details;
use egui::{Context, Frame, Id, Key, Modal, Modifiers, ScrollArea, Ui};
use tallyline_egui::{Theme, TypeStyle};
use tallyline_reporting::api::model::{ManualReview, ReportRow, ReviewField};

const MAX_WIDTH: f32 = 700.0;
const DIALOG_INSET: f32 = 8.0;

pub(crate) struct Confirmation {
    request: ManualReviewCommand,
    focus: DialogFocus,
}

enum DialogFocus {
    Opening,
    Active(Option<Id>),
    Returning(Id),
}

impl DialogPresenter {
    /// Opens a confirmation only after an explicit action on a current required decision.
    pub fn open_manual_confirmation(&mut self, state: &ManualReviewState, field: ReviewField) {
        self.manual_confirmation = state.confirm(field).map(|request| Confirmation {
            request,
            focus: DialogFocus::Opening,
        });
    }
    /// Reports whether the user has requested a manual value confirmation.
    #[must_use]
    pub const fn manual_confirmation_open(&self) -> bool {
        matches!(&self.manual_confirmation, Some(dialog) if !matches!(dialog.focus, DialogFocus::Returning(_)))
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
        let Confirmation { request, focus } = self.manual_confirmation.take()?;
        let ManualReviewAction::Confirm(field) = request.action else {
            return None;
        };
        if !state.is_current(&request) || !state.needs_confirmation(field) {
            return None;
        }
        let origin = match focus {
            DialogFocus::Opening => context.memory(|memory| memory.focused()),
            DialogFocus::Active(origin) => origin,
            DialogFocus::Returning(id) => {
                if let Some(trigger) = context.read_response(id)
                    && trigger.enabled()
                {
                    trigger.request_focus();
                    trigger.scroll_to_me(None);
                }
                context.request_repaint();
                return None;
            }
        };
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
                ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::ReviewConfirmTitle)));
                ui.label(format!(
                    "{} {}",
                    catalogue.label(subject),
                    row.commodity().0
                ));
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
                            TypeStyle::BODY_STRONG
                                .text(catalogue.label(Message::ReviewApprovalScope)),
                        );
                        comparison(ui, review, field, catalogue, theme);
                        evidence(ui);
                        page_details(ui, viewport.height());
                    });
                ui.horizontal_wrapped(|ui| {
                    let approve = ui.button(tallyline_egui::button_text(
                        catalogue.label(Message::ReviewApprove),
                    ));
                    let cancel = ui.button(tallyline_egui::button_text(
                        catalogue.label(Message::ReviewCancel),
                    ));
                    if matches!(focus, DialogFocus::Opening) {
                        cancel.request_focus();
                    }
                    if cancel.clicked() {
                        ui.close();
                    }
                    if approve.clicked() {
                        approve.surrender_focus();
                        cancel.surrender_focus();
                    }
                    approve.clicked()
                })
                .inner
            });
        if modal.should_close() {
            if let Some(id) = origin {
                self.manual_confirmation = Some(Confirmation {
                    request,
                    focus: DialogFocus::Returning(id),
                });
            }
            context.request_repaint();
            return None;
        }
        if modal.inner {
            return Some(request);
        }
        self.manual_confirmation = Some(Confirmation {
            request,
            focus: DialogFocus::Active(origin),
        });
        None
    }
}

fn exact_value(
    row: &ReportRow,
    field: ReviewField,
    catalogue: &Catalogue,
) -> Option<(Message, String)> {
    Some(match field {
        ReviewField::Price(_) => (
            Message::ReviewPrice,
            format!(
                "{} {}",
                crate::number_text::price(row.price()?, catalogue),
                catalogue.label(Message::ReviewPerScu)
            ),
        ),
        ReviewField::Stock(_) => (
            Message::ReviewStock,
            format!(
                "{} {}",
                crate::number_text::quantity(row.stock()?, catalogue),
                catalogue.label(Message::ReviewScu)
            ),
        ),
        ReviewField::Status(_) => (
            Message::ReviewStatus,
            format!(
                "{} {}",
                catalogue.label(Message::ReviewStatusValue),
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
                manual_review_details::price_details(ui, review, *price, catalogue, theme);
            }
        }
        ReviewField::Stock(row) => {
            if let Some(stock) = review.stocks().iter().find(|stock| stock.row() == row) {
                manual_review_details::stock_details(ui, review, *stock, catalogue, theme);
            }
        }
        ReviewField::Status(row) => {
            if let Some(status) = review.statuses().iter().find(|status| status.row() == row) {
                manual_review_details::status_details(ui, review, *status, catalogue, theme);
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
