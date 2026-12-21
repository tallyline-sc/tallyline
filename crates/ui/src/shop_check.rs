// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unconfirmed readings from the corrected shop of a queued capture.

use crate::api::{Catalogue, ShellState};
use crate::attachment_controls::status;
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::panel_reading::{PanelReading, PanelRequest};
use crate::shop_fields::ShopReview;
use egui::Ui;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::CaptureId;
use tallyline_workflows::api::ShopDetector;
use tallyline_workflows::api::model::ShopPreview;

/// One local reading of the displayed shop against its mapped commodity catalogue.
pub struct ShopCheck {
    capture: CaptureId,
    request: PanelRequest,
}

impl ShopCheck {
    /// Returns the identity to echo with the worker reply.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.request.ticket
    }

    /// Returns candidate rows without recognised text, or `None` if reading failed.
    #[must_use]
    pub fn read(self, detector: &mut impl ShopDetector) -> Option<ShopPreview> {
        ShopPreview::read_capture(
            self.capture,
            self.request.panels,
            &self.request.snapshot,
            detector,
        )
    }
}

impl ShellState {
    pub(crate) fn receive_shop(&mut self, ticket: InspectionTicket, rows: Option<ShopPreview>) {
        let Some(form) = &mut self.recovery.form else {
            return;
        };
        if !form.readings.shop.waiting_for(ticket) {
            return;
        }
        let current = rows.filter(|preview| {
            let Some((id, pair)) = preview.capture() else {
                return preview.reading().is_none();
            };
            self.captures
                .selected()
                .is_some_and(|target| target.id == id)
                && matches!(&form.result, Some(Ok(panels)) if std::sync::Arc::ptr_eq(panels, pair))
        });
        form.readings.terminals.prepare(ticket);
        form.readings
            .shop
            .receive(ticket, current.map(|rows| ShopReview::new(ticket, rows)));
    }

    /// Transfers one explicit shop check to the local worker.
    pub fn take_shop_check(&mut self) -> Option<ShopCheck> {
        Some(ShopCheck {
            capture: self.captures.selected()?.id,
            request: self.recovery.form.as_mut()?.readings.shop.take()?,
        })
    }
}

impl PanelReading<Option<ShopReview>> {
    pub(crate) fn show_shop(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
        image: &crate::attachment_image::AttachmentImage,
        pair: Option<&crate::shop_comparison::Pair>,
    ) {
        let message = match self {
            Self::Idle => return,
            Self::Queued(_) | Self::Waiting(_) => Message::QueueShopWaiting,
            Self::Ready(None) => Message::QueueShopUnavailable,
            Self::Ready(Some(review)) => {
                if let Some(pair) = pair {
                    pair.show_coverage(ui, catalogue);
                    pair.show_names(ui, catalogue, snapshot);
                }
                let leading = review.cards.preview.first_leading().is_some()
                    && !pair.is_some_and(|p| p.continuity.continues(p.current.capture()));
                if leading {
                    status(ui, catalogue, leading_hint(&review.cards.preview));
                }
                if review.is_empty() && pair.is_none() {
                    review.clear_selection();
                    if leading {
                        return;
                    }
                    Message::QueueShopEmpty
                } else {
                    status(ui, catalogue, Message::QueueShopReview);
                    review.show(ui, catalogue, snapshot, image, pair);
                    return;
                }
            }
        };
        status(ui, catalogue, message);
    }
}

fn leading_hint(preview: &ShopPreview) -> Message {
    if preview
        .candidates()
        .first()
        .is_none_or(|row| row.side.is_none())
    {
        Message::QueueShopSideUnclear
    } else if preview.thumb().is_none() {
        Message::QueueShopMissingTrack
    } else {
        Message::QueueShopLeading
    }
}
