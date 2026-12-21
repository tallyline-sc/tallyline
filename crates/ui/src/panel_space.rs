// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared local reserve warning for folders and the queue.

use crate::api::model::LocalCommand;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::{pending_action, status_line};
use tallyline_egui::{Theme, symbols};
use tallyline_workflows::api::model::PanelSpace;

#[derive(Default)]
pub(crate) struct SpaceCheck {
    warning: Option<Message>,
    write_bytes: u64,
    preview: Option<InspectionTicket>,
    retry: Retry,
    reveal: bool,
}

#[derive(Default)]
enum Retry {
    #[default]
    Idle,
    Requested,
    Waiting,
}

impl SpaceCheck {
    pub(crate) fn select_preview(&mut self, preview: InspectionTicket) {
        if self.preview.is_some_and(|ticket| ticket != preview) {
            self.preview = None;
            self.write_bytes = 0;
            self.retry = Retry::Requested;
        }
    }

    pub(crate) fn blocked(
        &mut self,
        preview: InspectionTicket,
        write_bytes: u64,
        space: PanelSpace,
    ) {
        self.preview = (write_bytes != 0).then_some(preview);
        self.write_bytes = write_bytes;
        self.receive(write_bytes, space);
    }

    pub(crate) fn unavailable(&mut self) {
        self.receive(self.write_bytes, PanelSpace::Unknown);
    }

    pub(crate) fn reserve_changed(&mut self) {
        if self.write_bytes == 0 {
            *self = Self::default();
        } else {
            self.retry = Retry::Requested;
        }
    }

    pub(crate) fn receive(&mut self, write_bytes: u64, space: PanelSpace) {
        if self.write_bytes != write_bytes {
            return;
        }
        self.retry = Retry::Idle;
        self.warning = match space {
            PanelSpace::Ready => {
                self.write_bytes = 0;
                self.preview = None;
                None
            }
            PanelSpace::Low => Some(Message::SettingsSpaceLow),
            PanelSpace::Unknown => Some(Message::SettingsSpaceUnknown),
        };
    }

    pub(crate) fn reveal_retry(&mut self) {
        self.reveal = true;
    }

    pub(crate) fn needs_attention(&self) -> bool {
        self.warning.is_some()
    }
}

impl ShellState {
    /// Drains one explicit recheck while keeping the warning visible.
    pub fn take_panel_space(&mut self) -> Option<LocalCommand> {
        if matches!(self.panel_space.retry, Retry::Requested) {
            self.panel_space.retry = Retry::Waiting;
            Some(LocalCommand::CheckPanelSpace {
                write_bytes: self.panel_space.write_bytes,
            })
        } else {
            None
        }
    }

    pub(crate) fn show_panel_space(
        &mut self,
        ui: &mut egui::Ui,
        catalogue: &Catalogue,
        theme: Theme,
    ) {
        let Some(key) = self.panel_space.warning else {
            return;
        };
        let warning = status_line::announce(
            ui,
            catalogue.label(key),
            symbols::DEVICE_SD_CARD,
            "caution-fg",
            theme,
        );
        let pending =
            !self.ready() || self.busy() || !matches!(self.panel_space.retry, Retry::Idle);
        let trigger = pending_action::button(
            ui,
            catalogue.label(Message::SettingsSpaceRetry),
            pending,
            &[warning.id],
        );
        let reveal = std::mem::take(&mut self.panel_space.reveal);
        if reveal {
            trigger.request_focus();
        }
        crate::control_focus::retain_labelled(ui, &trigger, &warning);
        if !reveal && !pending && trigger.clicked() {
            self.panel_space.retry = Retry::Requested;
        }
    }
}
