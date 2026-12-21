// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised, path-free folder preview results.

use super::{Catalogue, Message};
use crate::api::model::FolderEstimate;
use crate::reference_views;
use fluent_bundle::FluentArgs;
use tallyline_capture::api::model::FrozenAssignment;
use tallyline_game::api::model::GameEnvironment;

impl Catalogue {
    pub(crate) fn folder_status(&self, number: usize, status: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("number", number.to_string());
        args.set("status", status);
        self.format(Message::SettingsFolderStatus, &args)
    }

    pub(crate) fn folder_channel(&self, channel: Option<GameEnvironment>) -> String {
        let Some(channel) = channel else {
            return self.label(Message::SettingsFolderUnknown).to_owned();
        };
        let mut args = FluentArgs::new();
        args.set("channel", reference_views::channel_name(channel, self));
        self.format(Message::SettingsFolderChannel, &args)
    }

    pub(crate) fn folder_target(
        &self,
        bound: Message,
        assignment: Option<FrozenAssignment>,
    ) -> String {
        match assignment {
            None => self.label(Message::SettingsFolderUnmapped).to_owned(),
            Some(FrozenAssignment::Pending(_)) => {
                self.label(Message::SettingsFolderPending).to_owned()
            }
            Some(FrozenAssignment::Bound {
                channel,
                environment,
                ..
            }) => self.channel_target(
                bound,
                reference_views::channel_name(channel, self),
                reference_views::environment_name(environment, self),
            ),
        }
    }

    pub(crate) fn folder_counts(&self, included: u64, skipped: u64) -> String {
        let mut args = FluentArgs::new();
        args.set("included", included.to_string());
        args.set("skipped", skipped.to_string());
        self.format(Message::SettingsFolderCounts, &args)
    }

    pub(crate) fn folder_issues(&self, estimate: &FolderEstimate) -> Option<String> {
        let mut args = FluentArgs::new();
        let counts = [
            ("links", estimate.links),
            ("unavailable", estimate.unavailable),
            ("invalid", estimate.invalid_times),
            ("changed", estimate.changed),
        ];
        if counts.iter().all(|(_, value)| *value == 0) {
            return None;
        }
        for (name, value) in counts {
            args.set(name, value.to_string());
        }
        Some(self.format(Message::SettingsFolderIssues, &args))
    }
}
