// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference browsing transitions through the shell application boundary.

use super::{ShellState, View};
use crate::background_failure::BackgroundFailure;
use std::sync::Arc;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{ReferenceSnapshot, ReferenceState, UexEnvironment};
use tallyline_shared_kernel::api::model::Timestamp;

impl ShellState {
    /// Returns user-owned reference browsing state.
    #[must_use]
    pub const fn references(&self) -> &crate::api::model::ReferenceBrowser {
        &self.references
    }

    /// Returns editable reference browsing state.
    pub fn references_mut(&mut self) -> &mut crate::api::model::ReferenceBrowser {
        &mut self.references
    }

    /// Returns the snapshot selected through the durable game-channel mapping.
    #[must_use]
    pub fn reference_snapshot(&self) -> Option<&ReferenceSnapshot> {
        self.channel_snapshot(self.references.channel())
            .map(AsRef::as_ref)
    }

    pub(crate) fn channel_snapshot(
        &self,
        channel: GameEnvironment,
    ) -> Option<&Arc<ReferenceSnapshot>> {
        let mapping = &self.game_witness.settings.environment_mapping;
        self.references
            .shared_snapshot(mapping.environment(channel))
    }

    pub(super) fn update_references(
        &mut self,
        live: ReferenceSnapshot,
        ptu: ReferenceSnapshot,
        observed_at: Timestamp,
    ) {
        let snapshot = |environment| match environment {
            UexEnvironment::Live => &live,
            UexEnvironment::Ptu => &ptu,
        };
        self.refresh_capture_reviews(snapshot);
        let mapping = &self.game_witness.settings.environment_mapping;
        let incoming = |channel| snapshot(mapping.environment(channel));
        if let Some(report) = self.manual.selected() {
            self.manual
                .review_reference_changed(incoming(report.key().environment()));
        }
        if self.manual.inspector.active()
            && let Some(channel) = self.manual.chosen_channel()
            && self
                .channel_snapshot(channel)
                .is_none_or(|current| !current.same_terminal_catalogue(incoming(channel)))
        {
            self.manual.inspector.clear_hints();
        }
        self.references.updated(live, ptu, observed_at);
        self.reference_notice = None;
    }

    fn refresh_capture_reviews<'a>(
        &mut self,
        incoming: impl Fn(UexEnvironment) -> &'a ReferenceSnapshot,
    ) {
        let unchanged = |current: &ReferenceSnapshot| {
            let next = incoming(current.environment());
            next.state() == ReferenceState::Offline && current.same_review_data(next)
        };
        if self
            .comparison
            .catalogue()
            .is_some_and(|data| !unchanged(data))
        {
            self.comparison = Default::default();
        }
        let Some(target) = self.captures.selected() else {
            return;
        };
        let Some(form) = &mut self.recovery.form else {
            return;
        };
        let current = self.references.snapshot(target.environment);
        if current.is_some_and(unchanged) {
            return;
        }
        form.readings.shop = Default::default();
        form.readings.terminals = Default::default();
        if current.is_none_or(|data| !data.same_terminal_catalogue(incoming(target.environment))) {
            form.readings.location = Default::default();
        }
    }

    /// Opens the reference browser in direct response to a user action.
    pub fn show_reference(&mut self) {
        self.ocr.hide_panels();
        self.view = View::Reference;
    }

    /// Selects only a terminal present in the mapped vocabulary and requests its prices.
    pub fn open_reference_terminal(
        &mut self,
        id: tallyline_shared_kernel::api::model::TerminalId,
    ) -> bool {
        if self
            .reference_snapshot()
            .is_some_and(|snapshot| snapshot.terminals("").iter().any(|item| item.id() == id))
        {
            self.references.open_terminal(id);
            true
        } else {
            false
        }
    }

    /// Selects only a commodity present in the mapped vocabulary.
    pub fn select_reference_commodity(
        &mut self,
        id: tallyline_shared_kernel::api::model::CommodityId,
    ) -> bool {
        if self
            .reference_snapshot()
            .is_some_and(|snapshot| snapshot.commodities("").iter().any(|item| item.id() == id))
        {
            self.references.select_commodity(id);
            true
        } else {
            false
        }
    }

    /// Retains cached browsing data and displays a failed command delivery.
    pub fn reference_command_failed(&mut self) {
        self.references.unavailable();
        self.reference_notice = Some(BackgroundFailure::ReferenceUnavailable);
    }
}
