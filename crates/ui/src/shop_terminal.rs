// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local, capture-bound evidence for an explicit shop terminal choice.

use crate::api::model::BackgroundEvent;
use crate::api::{Catalogue, ShellState};
use crate::attachment_controls::{action, status};
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::location_check::terminal_label;
use crate::panel_reading::PanelReading;
use egui::Ui;
use std::sync::Arc;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::{CaptureId, TerminalId, Timestamp};
use tallyline_workflows::api::model::{
    Assortment, CheckedShop, LocationHints, ShopPreview, ShopTerminalRefusal, ShopTerminals,
};

/// An immutable pair of readings and the catalogue used to produce them.
pub struct ShopTerminalCheck {
    ticket: InspectionTicket,
    capture: CaptureId,
    snapshot: Arc<ReferenceSnapshot>,
    preview: Arc<ShopPreview>,
    hints: LocationHints,
}

impl ShopTerminalCheck {
    /// Returns the identity of the last reading to complete.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.ticket
    }

    /// Compares the captured trade side against local prices on the worker.
    #[must_use]
    pub fn assess(self, now: Timestamp) -> BackgroundEvent {
        BackgroundEvent::ShopTerminalsChecked {
            ticket: self.ticket,
            result: CheckedShop::assess(
                self.capture,
                self.snapshot,
                now,
                &self.hints,
                self.preview,
            )
            .map(Arc::new),
        }
    }
}

impl ShellState {
    /// Transfers a completed, corrected pair to the local comparison worker once.
    pub fn take_shop_terminal_check(&mut self) -> Option<ShopTerminalCheck> {
        let target = self.captures.selected()?;
        let readings = &self.recovery.form.as_ref()?.readings;
        let TerminalReview::Available(ticket) = readings.terminals else {
            return None;
        };
        let PanelReading::Ready(hints @ LocationHints::Candidates(_)) = &readings.location else {
            return None;
        };
        let PanelReading::Ready(Some(shop)) = &readings.shop else {
            return None;
        };
        let snapshot = self
            .comparison
            .catalogue()
            .filter(|data| data.environment() == target.environment)
            .or_else(|| self.references().shared_snapshot(target.environment))?;
        let request = ShopTerminalCheck {
            ticket,
            capture: target.id,
            snapshot: Arc::clone(snapshot),
            preview: Arc::clone(&shop.cards.preview),
            hints: hints.clone(),
        };
        self.recovery.form.as_mut()?.readings.terminals = TerminalReview::Waiting(ticket);
        Some(request)
    }
}

#[derive(Default)]
pub(crate) enum TerminalReview {
    #[default]
    Idle,
    Available(InspectionTicket),
    Waiting(InspectionTicket),
    Failed(ShopTerminalRefusal),
    Ready {
        checked: Arc<CheckedShop>,
        selected: Option<TerminalId>,
        start: usize,
    },
}

impl TerminalReview {
    pub(crate) fn prepare(&mut self, ticket: InspectionTicket) {
        *self = Self::Available(ticket);
    }

    pub(crate) fn waiting(&self) -> bool {
        matches!(self, Self::Waiting(_))
    }

    pub(crate) fn receive(
        &mut self,
        ticket: InspectionTicket,
        result: Result<Arc<CheckedShop>, ShopTerminalRefusal>,
    ) {
        if matches!(self, Self::Waiting(current) if *current == ticket) {
            *self = match result {
                Ok(checked) => Self::Ready {
                    checked,
                    selected: None,
                    start: 0,
                },
                Err(reason) => Self::Failed(reason),
            };
        }
    }

    pub(crate) fn selection_available(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }

    pub(crate) fn selection(&self) -> Option<(&Arc<CheckedShop>, TerminalId)> {
        let Self::Ready {
            checked,
            selected: Some(id),
            ..
        } = self
        else {
            return None;
        };
        Some((checked, *id))
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
    ) {
        let key = match self {
            Self::Idle | Self::Available(_) | Self::Failed(ShopTerminalRefusal::UnclearSide) => {
                return;
            }
            Self::Waiting(_) => Message::QueueTerminalWaiting,
            Self::Failed(ShopTerminalRefusal::LimitExceeded) => Message::QueueTerminalLimit,
            Self::Failed(ShopTerminalRefusal::Unavailable) => Message::QueueTerminalUnavailable,
            Self::Ready {
                checked,
                selected,
                start,
            } => {
                choices(
                    ui,
                    catalogue,
                    snapshot,
                    checked.terminals(),
                    selected,
                    start,
                );
                return;
            }
        };
        status(ui, catalogue, key);
    }
}

fn choices(
    ui: &mut Ui,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    checked: &ShopTerminals,
    selected: &mut Option<TerminalId>,
    start: &mut usize,
) {
    ui.label(catalogue.label(Message::QueueTerminalPick));
    let mut page = crate::shop_options::Page::show(
        ui,
        catalogue,
        start,
        checked.candidates(),
        [Message::QueueTerminalPrevious, Message::QueueTerminalNext],
    );
    for candidate in page.options {
        let id = candidate.terminal();
        let Some(label) = terminal_label(snapshot, id, catalogue) else {
            continue;
        };
        let scope = egui::UiBuilder::new()
            .scope_id(ui.make_persistent_id((Message::QueueTerminalPick, id)));
        if ui
            .scope_builder(scope, |ui| page.choose(ui, &label, *selected == Some(id)))
            .inner
        {
            *selected = Some(id);
            crate::shell::wake_up(ui.ctx());
        }
        show_assortment(ui, catalogue, snapshot, candidate.assessment());
    }
    if let Some(id) = *selected
        && let Some(label) = terminal_label(snapshot, id, catalogue)
    {
        ui.label(format!(
            "{} · {label}",
            catalogue.label(Message::QueueTerminalChosen)
        ));
    }
    if action(
        ui,
        catalogue,
        Message::QueueTerminalClear,
        selected.is_some(),
    ) {
        page.restore_focus(ui);
        *selected = None;
        crate::shell::wake_up(ui.ctx());
    }
}

fn show_assortment(
    ui: &mut Ui,
    catalogue: &Catalogue,
    snapshot: &ReferenceSnapshot,
    assessment: &Assortment,
) {
    match assessment {
        Assortment::ContainsAll => ui.label(catalogue.label(Message::QueueTerminalMatch)),
        Assortment::NoReference => ui.label(catalogue.label(Message::QueueTerminalNoReference)),
        Assortment::LocationAssortmentMismatch(missing) => {
            let warning = ui.label(catalogue.label(Message::QueueTerminalMismatch));
            for &id in missing {
                ui.label(crate::group_review::commodity_label(
                    id,
                    snapshot.commodity(id).map(|good| good.name()),
                ));
            }
            warning
        }
    };
}
