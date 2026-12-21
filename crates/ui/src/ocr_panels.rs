// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One checkable masked source without any manual attachment or submission action.

mod link;

use crate::api::Catalogue;
use crate::attachment_controls::status;
use crate::catalogue::Message;
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::panel_inspection::PanelView;
use crate::shop_fields::{Field, Row, Selection};
use egui::Ui;
pub(crate) use link::{Jump, Link, origin};
use tallyline_workflows::api::model::{OcrCard, OcrDraftError, OcrPanelKey, PanelView as Panels};

/// A single request for the displayed source binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrPanelRequest {
    /// Distinguishes retries of the same selection.
    pub ticket: InspectionTicket,
    /// Expected report, capture and masked file digest.
    pub key: OcrPanelKey,
}

#[derive(Default)]
pub(crate) enum Preview {
    #[default]
    Closed,
    Queued(OcrPanelRequest, Option<Field>),
    Waiting(OcrPanelRequest, Option<Field>),
    Failed,
    Ready(Box<Opened>),
}

pub(crate) struct Opened {
    request: OcrPanelRequest,
    pair: Panels,
    views: [PanelView; 2],
    selected: Option<Selection>,
    jump: Option<Field>,
}

impl Opened {
    pub(crate) fn forget_original(&mut self) {
        if self
            .selected
            .as_ref()
            .is_some_and(|s| matches!(s.row, Row::Original(_)))
        {
            self.selected = None;
        }
    }

    pub(crate) fn show_original(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        card: &OcrCard,
        values: &crate::shop_fields::Values<'_>,
    ) -> bool {
        let [_, shop] = &mut self.views;
        shop.load(ui, &self.pair.shop);
        let Some(image) = &shop.image else {
            return false;
        };
        crate::shop_fields::original_fields(ui, catalogue, card, values, image, &mut self.selected);
        true
    }

    fn focus(&mut self, card: Option<&OcrCard>, field: Field) {
        let Some(card) = card else {
            self.selected = None;
            return;
        };
        Selection::focus(&mut self.selected, Row::Current(card.index), field);
    }

    fn detail(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        target: &egui::Response,
        card: &OcrCard,
        field: Field,
    ) {
        let jump = self.jump.take_if(|pending| *pending == field);
        let Some(selected) = self.selected.as_mut() else {
            return;
        };
        if selected.field != field || selected.row != Row::Current(card.index) {
            return;
        }
        let [_, shop] = &mut self.views;
        shop.load(ui, &self.pair.shop);
        let Some(image) = shop.image.as_ref() else {
            return;
        };
        let id = ui.make_persistent_id((self.request.ticket.0, card.index, selected.field));
        ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
            let back = crate::shop_fields::detail_navigation(ui, catalogue, target);
            if jump.is_some() && target.has_focus() {
                back.request_focus();
            }
            let detail = selected.evidence(ui, catalogue, image, &card.row, id, &[]);
            crate::control_focus::reveal_detail(ui, target, detail);
            crate::control_focus::reveal_detail(ui, &back, detail);
        });
    }
}

impl Preview {
    pub(crate) fn clear_detail(&mut self) {
        if let Self::Ready(opened) = self {
            opened.selected = None;
            opened.jump = None;
        }
    }

    pub(crate) fn inspect(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        target: &egui::Response,
        link: Option<&Link<'_>>,
        field: Field,
    ) -> Option<Jump> {
        if target.clicked()
            && let Some(link) = link
            && !self.shows(link.key)
        {
            target.request_focus();
            return Some(Jump {
                page: link.page,
                key: link.key,
                detail: Some(field),
            });
        }
        if let Self::Ready(opened) = self {
            let card = link
                .filter(|source| source.key == opened.request.key)
                .map(|source| source.card);
            if target.clicked() || target.has_focus() {
                opened.focus(card, field);
            }
            if let Some(card) = card {
                opened.detail(ui, catalogue, target, card, field);
            }
        }
        None
    }

    pub(crate) fn shop_image(
        &mut self,
        ui: &Ui,
        key: OcrPanelKey,
    ) -> Option<&crate::attachment_image::AttachmentImage> {
        let Self::Ready(opened) = self else {
            return None;
        };
        if opened.request.key != key {
            return None;
        }
        let [_, shop] = &mut opened.views;
        shop.load(ui, &opened.pair.shop);
        shop.image.as_deref()
    }

    pub(crate) fn open(
        &mut self,
        sequence: &mut InspectionSequence,
        key: OcrPanelKey,
        field: Option<Field>,
    ) {
        if let Self::Waiting(request, target) | Self::Queued(request, target) = self
            && request.key == key
        {
            *target = field;
            return;
        }
        *self = match sequence.next() {
            Some(ticket) => Self::Queued(OcrPanelRequest { ticket, key }, field),
            None => Self::Failed,
        };
    }

    pub(crate) fn shows(&self, key: OcrPanelKey) -> bool {
        matches!(self, Self::Ready(opened) if opened.request.key == key)
    }

    pub(crate) fn take_request(&mut self) -> Option<OcrPanelRequest> {
        let Self::Queued(request, field) = *self else {
            return None;
        };
        *self = Self::Waiting(request, field);
        Some(request)
    }

    pub(crate) fn receive(
        &mut self,
        request: OcrPanelRequest,
        result: Result<Box<Panels>, OcrDraftError>,
    ) {
        let Self::Waiting(expected, jump) = *self else {
            return;
        };
        if request == expected {
            *self = match result {
                Ok(pair) => Self::Ready(Box::new(Opened {
                    request,
                    pair: *pair,
                    views: Default::default(),
                    selected: None,
                    jump,
                })),
                Err(_) => Self::Failed,
            };
        }
    }

    pub(crate) fn toggle(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        sequence: &mut InspectionSequence,
        key: OcrPanelKey,
        number: usize,
    ) {
        let label = match self {
            Self::Closed => Message::HomeOcrShowSource,
            Self::Failed => Message::HomeOcrRetrySource,
            Self::Queued(..) | Self::Waiting(..) | Self::Ready(..) => Message::HomeOcrHideSource,
        };
        if crate::attachment_controls::disclosure(
            ui,
            ui.make_persistent_id(Message::HomeOcrShowSource),
            catalogue.numbered(label, number),
            label == Message::HomeOcrHideSource,
        ) {
            match self {
                Self::Closed | Self::Failed => self.open(sequence, key, None),
                Self::Queued(..) | Self::Waiting(..) | Self::Ready(..) => *self = Self::Closed,
            }
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn display(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        before: impl FnOnce(&mut Ui, &mut Option<Selection>),
    ) {
        match self {
            Self::Closed => (),
            Self::Queued(..) | Self::Waiting(..) => {
                status(ui, catalogue, Message::HomeOcrLoadingSource);
            }
            Self::Failed => {
                status(ui, catalogue, Message::HomeOcrMissingSource);
            }
            Self::Ready(opened) => {
                ui.push_id(opened.request.ticket.0, |ui| {
                    crate::panel_display::show(
                        ui,
                        catalogue,
                        &mut opened.views,
                        &opened.pair.location,
                        &opened.pair.shop,
                        |ui, _| {
                            before(ui, &mut opened.selected);
                            status(ui, catalogue, Message::HomeOcrSourceReady);
                        },
                    )
                });
            }
        }
    }
}
