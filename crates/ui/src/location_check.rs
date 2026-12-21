// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One voluntary comparison against the mapped local terminal cache.

use crate::api::{Catalogue, ShellState};
use crate::attachment_controls::status;
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::panel_reading::{PanelReading, PanelRequest};
use egui::Ui;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::{ImageRaster, TerminalId};
use tallyline_workflows::api::model::LocationHints;

/// A single request for the masked selector in an inspected pair.
pub struct LocationCheck(PanelRequest);

impl LocationCheck {
    /// Returns the identity to echo with the worker reply.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.0.ticket
    }

    /// Compares the local reading without passing the text to the window.
    #[must_use]
    pub fn read(self, read: impl FnOnce(&ImageRaster) -> Option<String>) -> LocationHints {
        self.0.panels.location_hints(&self.0.snapshot, read)
    }
}

impl ShellState {
    /// Transfers one explicit location check to the local worker.
    pub fn take_location_check(&mut self) -> Option<LocationCheck> {
        self.recovery
            .form
            .as_mut()
            .and_then(|form| form.readings.location.take())
            .or_else(|| {
                self.manual_mut()
                    .inspector
                    .form
                    .as_mut()?
                    .readings
                    .location
                    .take()
            })
            .map(LocationCheck)
    }
}

impl PanelReading<LocationHints> {
    pub(crate) fn show_locations(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
    ) {
        let message = match self {
            Self::Idle => return,
            Self::Queued(_) | Self::Waiting(_) => Message::AttachmentLocationWaiting,
            Self::Ready(LocationHints::Unknown) => Message::AttachmentLocationUnknown,
            Self::Ready(LocationHints::LimitExceeded) => Message::AttachmentLocationLimit,
            Self::Ready(LocationHints::Unavailable) => Message::AttachmentLocationUnavailable,
            Self::Ready(LocationHints::Candidates(ids)) => {
                status(ui, catalogue, Message::AttachmentLocationSuggestions);
                for id in ids {
                    if let Some(label) = terminal_label(snapshot, *id, catalogue) {
                        ui.label(label);
                    }
                }
                return;
            }
        };
        status(ui, catalogue, message);
    }
}

pub(crate) fn terminal_label(
    snapshot: &ReferenceSnapshot,
    id: TerminalId,
    catalogue: &Catalogue,
) -> Option<String> {
    let text = snapshot.terminal(id)?.text();
    let name = if text.display_name.is_empty() {
        &text.name
    } else {
        &text.display_name
    };
    let id_label = catalogue.label(Message::ReferenceId);
    let place = &text.location;
    Some(if place.is_empty() || place == name {
        format!("{name} · {id_label} {}", id.0)
    } else {
        format!("{name} · {place} · {id_label} {}", id.0)
    })
}
