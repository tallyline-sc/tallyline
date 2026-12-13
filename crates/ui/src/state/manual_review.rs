// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual review view and dialog composition on owned shell fields.

use super::ShellState;
use crate::api::Catalogue;
use crate::api::model::{ManualCommand, ManualReviewAction};
use crate::catalogue::Message;
impl ShellState {
    pub(crate) fn show_review(&mut self, ui: &mut egui::Ui, catalogue: &Catalogue) {
        let Some(report) = self.manual.selected() else {
            self.dialogs.manual_confirmation = None;
            return;
        };
        let environment = self
            .game_witness
            .settings
            .environment_mapping
            .environment(report.key().environment());
        let snapshot = self.references.snapshot(environment).cloned();
        if self.manual.inputs_pending() {
            self.dialogs.manual_confirmation = None;
            ui.label(catalogue.label(Message::ReviewPending));
            return;
        }
        if !self.manual.busy
            && let Some(command) = self.manual.review.take_deferred_focus()
        {
            self.manual.queue(ManualCommand::Review(command));
        }
        if let Some(snapshot) = snapshot.as_ref() {
            self.manual.request_review(snapshot);
        }
        let theme = crate::api::resolve_theme(self.settings.theme(), ui.ctx().system_theme());
        if let Some(command) = crate::manual_review_views::show_manual_review(
            ui,
            &mut self.manual.review,
            catalogue,
            theme,
        ) {
            if self.manual.busy {
                if let ManualReviewAction::Focus(field) = command.action {
                    self.manual.review.defer_focus(field);
                }
            } else {
                match command.action {
                    ManualReviewAction::Confirm(field) => self
                        .dialogs
                        .open_manual_confirmation(&self.manual.review, field),
                    ManualReviewAction::Focus(_) | ManualReviewAction::Reassess => {
                        self.manual.queue(ManualCommand::Review(command))
                    }
                }
            }
        }
        let entered = self.manual.selected().is_some_and(|report| {
            report
                .rows()
                .iter()
                .any(|row| row.price().is_some() || row.stock().is_some() || row.status().is_some())
        });
        if ui
            .add_enabled(
                snapshot.is_some() && entered && !self.manual.busy,
                egui::Button::new(tallyline_egui::button_text(
                    catalogue.label(Message::ReviewRetry),
                )),
            )
            .clicked()
            && let Some(snapshot) = snapshot.as_ref()
        {
            self.manual.retry_review(snapshot);
        }
        let selected_matches = self.manual.review.review().is_some_and(|review| {
            self.manual.selected().is_some_and(|report| {
                report.id() == review.report().id() && report.version() == review.report().version()
            })
        });
        if !selected_matches || self.manual.busy {
            self.dialogs.manual_confirmation = None;
        }
        let texture = self.manual.attachment.texture.clone();
        let preview_valid = self
            .manual
            .attachment
            .preview
            .as_ref()
            .is_some_and(|preview| {
                self.manual.selected().is_some_and(|report| {
                    self.manual.attachment.preview_report == Some(report.id())
                        && report.attachment().is_some_and(|attachment| {
                            attachment.preview_confirmed()
                                && attachment.binding() == preview.binding()
                        })
                })
            });
        if let Some(command) = self.dialogs.show_manual_confirmation(
            ui.ctx(),
            &self.manual.review,
            catalogue,
            theme,
            |ui| {
                if preview_valid {
                    if let Some(texture) = texture {
                        ui.label(catalogue.label(Message::AttachmentFullSize));
                        egui::ScrollArea::horizontal()
                            .id_salt("review-private-preview")
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Image::new((texture.id(), texture.resolution_vec2()))
                                        .alt_text(catalogue.label(Message::AttachmentPreviewAlt)),
                                );
                            });
                    } else {
                        ui.label(catalogue.label(Message::ReviewViewAttachment));
                    }
                } else {
                    ui.label(catalogue.label(Message::ReviewNoPreview));
                }
            },
        ) {
            if let ManualReviewAction::Confirm(field) = command.action {
                self.manual.review.await_approval(field);
            }
            self.manual.queue(ManualCommand::Review(command));
        }
    }
}
