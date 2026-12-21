// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Age transitions for the most recently inspected OCR draft.

use std::time::Duration;
use tallyline_shared_kernel::api::model::{AgeConfirmation, ObservationAgeSettings, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, InspectionTicket};
use tallyline_workflows::api::model::OcrDraft;

pub(super) struct AgeWatch {
    ticket: InspectionTicket,
    observed: Timestamp,
    age: Option<AgeConfirmation>,
    settings: ObservationAgeSettings,
    last: Timestamp,
    next: Option<Timestamp>,
}

impl AgeWatch {
    pub(super) fn schedule(
        ticket: InspectionTicket,
        draft: &OcrDraft,
        settings: ObservationAgeSettings,
        checked: Timestamp,
    ) -> Option<Self> {
        if draft.recorded_expired() {
            return None;
        }
        let observed = draft.observation_time();
        let age = draft.review.age;
        Some(Self {
            ticket,
            observed,
            age,
            settings,
            last: checked,
            next: settings.next_change(observed, age, checked),
        })
    }

    pub(super) fn poll(
        &mut self,
        settings: ObservationAgeSettings,
        checked: Timestamp,
    ) -> Option<BackgroundEvent> {
        let changed = settings != self.settings
            || checked < self.last
            || self.next.is_some_and(|time| checked >= time);
        self.last = checked;
        if !changed {
            return None;
        }
        self.settings = settings;
        self.next = settings.next_change(self.observed, self.age, checked);
        Some(BackgroundEvent::OcrAgeChecked {
            ticket: self.ticket,
            checked,
        })
    }

    pub(super) fn limit_wait(&self, wait: Duration, now: Timestamp) -> Duration {
        let Some(next) = self.next else {
            return wait;
        };
        let remaining = next.millis().saturating_sub(now.millis());
        u64::try_from(remaining).map_or(wait, |millis| wait.min(Duration::from_millis(millis)))
    }
}
