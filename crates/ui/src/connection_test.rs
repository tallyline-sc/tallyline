// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One user-requested public connection check, independent of previews and account state.

use crate::api::model::LocalCommand;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use egui::{Button, Sense, Ui};
use std::borrow::Cow;
use tallyline_egui::TypeStyle;
use tallyline_reference_data::api::model::{ConnectionResult, UEX_BASE_URL, UEX_STATUS_RESOURCE};
use tallyline_shared_kernel::api::model::Timestamp;

#[derive(Default)]
pub(crate) enum ConnectionTest {
    #[default]
    Idle,
    Requested,
    Waiting,
    Undelivered,
    Finished {
        result: ConnectionResult,
        observed_at: Timestamp,
    },
}

impl ShellState {
    /// Drains one explicit test request and blocks repeat requests until its result arrives.
    pub fn take_connection_test(&mut self) -> Option<LocalCommand> {
        if matches!(self.connection_test, ConnectionTest::Requested) {
            self.connection_test = ConnectionTest::Waiting;
            Some(LocalCommand::TestConnection)
        } else {
            None
        }
    }
}

impl ConnectionTest {
    pub(crate) fn failed_delivery(&mut self) {
        if matches!(self, Self::Waiting) {
            *self = Self::Undelivered;
        }
    }

    pub(crate) fn receive(&mut self, result: ConnectionResult, observed_at: Timestamp) {
        if matches!(self, Self::Waiting) {
            *self = Self::Finished {
                result,
                observed_at,
            };
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, catalogue: &Catalogue) {
        ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::MenuConnectionTitle)));
        let destination = ui.label(format!("GET {UEX_BASE_URL}{UEX_STATUS_RESOURCE}"));
        let disclosure = ui.label(catalogue.label(Message::MenuConnectionDisclosure));
        let policy = ui.label(catalogue.label(Message::MenuConnectionPolicy));
        let pending = matches!(self, Self::Requested | Self::Waiting);
        let mut action = Button::new(tallyline_egui::button_text(
            catalogue.label(Message::MenuConnectionTest),
        ))
        .wrap();
        if pending {
            action = action.sense(Sense::focusable_noninteractive());
        }
        let trigger = ui.add(action);
        ui.ctx().accesskit_node_builder(trigger.id, |node| {
            for label in [destination.id, disclosure.id, policy.id] {
                node.push_described_by(label.accesskit_id());
            }
            if pending {
                node.set_busy();
                node.set_disabled();
            }
        });
        crate::control_focus::retain(ui, &trigger);
        if trigger.clicked() && !pending {
            *self = Self::Requested;
        }
    }

    pub(crate) fn message<'pack>(&self, catalogue: &'pack Catalogue) -> Option<Cow<'pack, str>> {
        let key = match self {
            Self::Idle => return None,
            Self::Requested | Self::Waiting => Message::MenuConnectionPending,
            Self::Undelivered => Message::MenuConnectionUnavailable,
            Self::Finished {
                result,
                observed_at,
            } => match result {
                ConnectionResult::Unavailable => Message::MenuConnectionUnavailable,
                ConnectionResult::TimedOut => Message::MenuConnectionTimeout,
                ConnectionResult::TransportFailure => Message::MenuConnectionFailure,
                ConnectionResult::Responded { http_status, body } => {
                    let text = catalogue.connection_response(*http_status, body, *observed_at);
                    return Some(Cow::Owned(text));
                }
            },
        };
        Some(Cow::Borrowed(catalogue.label(key)))
    }
}
