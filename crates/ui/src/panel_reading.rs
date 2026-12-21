// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session-local tickets and reference selection for masked panel readings.

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::reference_views;
use egui::Ui;
use std::sync::Arc;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{Endpoint, ReferenceSnapshot};
use tallyline_workflows::api::model::{LocationHints, PreparedPanels};

#[derive(Default)]
pub(crate) struct PanelReadings {
    pub(crate) location: PanelReading<LocationHints>,
    pub(crate) shop: PanelReading<Option<crate::shop_fields::ShopReview>>,
    pub(crate) terminals: crate::shop_terminal::TerminalReview,
}

impl PanelReadings {
    pub(crate) fn pending(&self) -> bool {
        self.location.pending() || self.shop.pending() || self.terminals.waiting()
    }
}

pub(crate) struct PanelRequest {
    pub(crate) ticket: InspectionTicket,
    pub(crate) panels: Arc<PreparedPanels>,
    pub(crate) snapshot: Arc<ReferenceSnapshot>,
}

#[derive(Default)]
pub(crate) enum PanelReading<T> {
    #[default]
    Idle,
    Queued(PanelRequest),
    Waiting(InspectionTicket),
    Ready(T),
}

impl<T> PanelReading<T> {
    pub(crate) fn waiting_for(&self, ticket: InspectionTicket) -> bool {
        matches!(self, Self::Waiting(current) if *current == ticket)
    }

    pub(crate) fn take(&mut self) -> Option<PanelRequest> {
        match std::mem::take(self) {
            Self::Queued(request) => {
                *self = Self::Waiting(request.ticket);
                Some(request)
            }
            other @ (Self::Idle | Self::Waiting(_) | Self::Ready(_)) => {
                *self = other;
                None
            }
        }
    }

    pub(crate) fn receive(&mut self, ticket: InspectionTicket, result: T) {
        if self.waiting_for(ticket) {
            *self = Self::Ready(result);
        }
    }

    fn pending(&self) -> bool {
        matches!(self, Self::Queued(_) | Self::Waiting(_))
    }

    fn button(
        &mut self,
        ui: &mut Ui,
        action: &mut ReadingAction<'_>,
        key: Message,
        unavailable: T,
    ) {
        let scope = egui::UiBuilder::new().scope_id(ui.make_persistent_id(key));
        let click = ui.scope_builder(scope, |ui| {
            crate::pending_action::clicked(
                ui,
                action.catalogue.label(key),
                action.busy,
                &[action.destination],
            )
        });
        if click.inner {
            action.busy = true;
            *self = match action.sequence.next() {
                Some(ticket) => Self::Queued(PanelRequest {
                    ticket,
                    panels: Arc::clone(action.panels),
                    snapshot: Arc::clone(action.snapshot),
                }),
                None => Self::Ready(unavailable),
            };
        }
    }
}

struct ReadingAction<'a> {
    busy: bool,
    catalogue: &'a Catalogue,
    destination: egui::Id,
    panels: &'a Arc<PreparedPanels>,
    snapshot: &'a Arc<ReferenceSnapshot>,
    sequence: &'a mut InspectionSequence,
}

pub(crate) enum PanelContext {
    Missing(Message),
    Manual(GameEnvironment, Arc<ReferenceSnapshot>),
    Capture {
        channel: GameEnvironment,
        snapshot: Option<Arc<ReferenceSnapshot>>,
        pair: Option<crate::shop_comparison::Pair>,
        checking_group: bool,
    },
}

impl PanelContext {
    pub(crate) fn checking_group(&self) -> bool {
        matches!(
            self,
            Self::Capture {
                checking_group: true,
                ..
            }
        )
    }

    pub(crate) fn for_capture(
        state: &mut ShellState,
        target: crate::capture_recovery::Target,
    ) -> Self {
        Self::Capture {
            channel: target.channel,
            snapshot: state
                .references()
                .shared_snapshot(target.environment)
                .cloned(),
            pair: state.shop_pair(),
            checking_group: state.checking_shop_group(),
        }
    }

    pub(crate) fn from_state(state: &ShellState) -> Self {
        if !state.channel_mapping_loaded() {
            return Self::Missing(Message::AttachmentLocationUnavailable);
        }
        let Some(channel) = state.manual().chosen_channel() else {
            return Self::Missing(Message::AttachmentLocationContext);
        };
        match state.channel_snapshot(channel) {
            Some(data) if data.fetched_at(Endpoint::Terminals).is_some() => {
                Self::Manual(channel, Arc::clone(data))
            }
            _ => Self::Missing(Message::AttachmentLocationCache),
        }
    }

    pub(crate) fn show(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        panels: &Arc<PreparedPanels>,
        sequence: &mut InspectionSequence,
        readings: &mut PanelReadings,
        image: &crate::attachment_image::AttachmentImage,
    ) {
        let (channel, snapshot) = match self {
            Self::Missing(reason) => {
                ui.label(catalogue.label(*reason));
                return;
            }
            Self::Capture { snapshot: None, .. } => {
                ui.label(catalogue.label(Message::AttachmentLocationCache));
                ui.label(catalogue.label(Message::QueueShopCache));
                return;
            }
            Self::Manual(channel, snapshot)
            | Self::Capture {
                channel,
                snapshot: Some(snapshot),
                ..
            } => (*channel, snapshot),
        };
        let destination = ui.label(format!(
            "{} · {}",
            reference_views::channel_name(channel, catalogue),
            reference_views::environment_name(snapshot.environment(), catalogue),
        ));
        let mut action = ReadingAction {
            busy: readings.pending() || self.checking_group(),
            catalogue,
            destination: destination.id,
            panels,
            snapshot,
            sequence,
        };
        if snapshot.fetched_at(Endpoint::Terminals).is_some() {
            readings.location.button(
                ui,
                &mut action,
                Message::AttachmentLocationCheck,
                LocationHints::Unavailable,
            );
            if readings.location.pending() {
                readings.terminals = Default::default();
            }
            if readings.terminals.selection_available() {
                ui.label(catalogue.label(Message::AttachmentLocationSuggestions));
            } else {
                readings.location.show_locations(ui, catalogue, snapshot);
            }
        } else {
            ui.label(catalogue.label(Message::AttachmentLocationCache));
        }
        if let Self::Capture { pair, .. } = self {
            if snapshot.fetched_at(Endpoint::Commodities).is_some() {
                readings
                    .shop
                    .button(ui, &mut action, Message::QueueShopRead, None);
                if readings.shop.pending() {
                    readings.terminals = Default::default();
                }
                readings.terminals.show(ui, catalogue, snapshot);
                let pair = pair.as_ref().filter(|pair| {
                    readings
                        .terminals
                        .selection()
                        .is_some_and(|(_, id)| id == pair.current.terminal())
                });
                readings
                    .shop
                    .show_shop(ui, catalogue, snapshot, image, pair);
            } else {
                ui.label(catalogue.label(Message::QueueShopCache));
            }
        }
    }
}
