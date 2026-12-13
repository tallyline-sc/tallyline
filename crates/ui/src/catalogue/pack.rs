// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The application only evaluates embedded, reviewed Fluent resources.

use super::Message;
use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use fluent_syntax::ast::Entry;
use std::collections::BTreeMap;
use std::io;

macro_rules! pack {
    ($tag:literal) => {
        &[
            include_str!(concat!("../../languages/", $tag, "/about.ftl")),
            include_str!(concat!("../../languages/", $tag, "/action.ftl")),
            include_str!(concat!("../../languages/", $tag, "/app.ftl")),
            include_str!(concat!("../../languages/", $tag, "/attachment.ftl")),
            include_str!(concat!("../../languages/", $tag, "/credentials.ftl")),
            include_str!(concat!("../../languages/", $tag, "/fan_kit.ftl")),
            include_str!(concat!("../../languages/", $tag, "/feedback.ftl")),
            include_str!(concat!("../../languages/", $tag, "/gallery.ftl")),
            include_str!(concat!("../../languages/", $tag, "/home.ftl")),
            include_str!(concat!("../../languages/", $tag, "/instance.ftl")),
            include_str!(concat!("../../languages/", $tag, "/manual.ftl")),
            include_str!(concat!("../../languages/", $tag, "/menu.ftl")),
            include_str!(concat!("../../languages/", $tag, "/onboarding.ftl")),
            include_str!(concat!("../../languages/", $tag, "/queue.ftl")),
            include_str!(concat!("../../languages/", $tag, "/reference.ftl")),
            include_str!(concat!("../../languages/", $tag, "/release.ftl")),
            include_str!(concat!("../../languages/", $tag, "/review.ftl")),
            include_str!(concat!("../../languages/", $tag, "/settings.ftl")),
            include_str!(concat!("../../languages/", $tag, "/shell.ftl")),
            include_str!(concat!("../../languages/", $tag, "/status.ftl")),
            include_str!(concat!("../../languages/", $tag, "/update.ftl")),
            include_str!(concat!("../../languages/", $tag, "/witness.ftl")),
        ]
    };
}

pub(super) const ENGLISH: &[&str] = pack!("en-GB");
pub(super) const GERMAN: &[&str] = pack!("de-DE");

pub(super) struct Pack {
    bundle: FluentBundle<FluentResource>,
    labels: BTreeMap<Message, String>,
}

impl Pack {
    pub(super) fn load(tag: &str, sources: &[&str]) -> io::Result<Self> {
        let locale = tag
            .parse::<unic_langid::LanguageIdentifier>()
            .map_err(io::Error::other)?;
        let mut bundle = FluentBundle::new_concurrent(vec![locale]);
        bundle.set_use_isolating(false);
        for source in sources {
            let resource =
                FluentResource::try_new((*source).to_owned()).map_err(|(_, errors)| {
                    io::Error::other(format!("Invalid bundled {tag} Fluent resource: {errors:?}"))
                })?;
            for entry in resource.entries() {
                if let Entry::Message(item) = entry
                    && item.value.is_none()
                {
                    return Err(io::Error::other(format!(
                        "Incomplete source message {}",
                        item.id.name
                    )));
                }
            }
            bundle.add_resource(resource).map_err(|errors| {
                io::Error::other(format!("Invalid {tag} message set: {errors:?}"))
            })?;
        }
        let labels = Message::ALL
            .iter()
            .copied()
            .filter(|id| !id.dynamic())
            .filter_map(|id| render(&bundle, id, None).map(|value| (id, value)))
            .collect();
        Ok(Self { bundle, labels })
    }

    pub(super) fn label(&self, id: Message) -> Option<&str> {
        self.labels.get(&id).map(String::as_str)
    }

    pub(super) fn format(&self, id: Message, args: &FluentArgs<'_>) -> Option<String> {
        render(&self.bundle, id, Some(args))
    }
}

fn render(
    bundle: &FluentBundle<FluentResource>,
    id: Message,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let pattern = bundle.get_message(id.id())?.value()?;
    let mut errors = Vec::new();
    let value = bundle.format_pattern(pattern, args, &mut errors);
    (errors.is_empty() && !value.is_empty()).then(|| value.into_owned())
}

impl Message {
    pub(super) fn dynamic(self) -> bool {
        matches!(
            self,
            Self::ManualInvalidPrice
                | Self::ManualInvalidStock
                | Self::ManualInvalidStatus
                | Self::QueueOverview
                | Self::QueueWithdrawRow
                | Self::QueueWithdrawing
                | Self::QueueWithdrawn
                | Self::QueueWithdrawalUnavailable
                | Self::QueueWithdrawalAppToken
                | Self::QueueWithdrawalCheckAccount
                | Self::QueueWithdrawalUpdateRequired
                | Self::QueueWithdrawalAcceptanceClosed
                | Self::QueueWithdrawalDailyQuota
                | Self::QueueWithdrawalRateLimited
                | Self::QueueWithdrawalApiChanged
                | Self::QueueWithdrawalInvalidResponse
                | Self::QueueWithdrawalNotFound
                | Self::QueueWithdrawalConsolidated
                | Self::QueueWithdrawalUncertain
                | Self::QueueWithdrawalInterrupted
                | Self::QueueWithdrawalRetry
                | Self::QueueResumeToken
                | Self::QueueResumeApi
                | Self::QueueResumeAccount
                | Self::QueueResumeUpdate
                | Self::QueueResumeChecking
                | Self::QueueResumeCheckLater
                | Self::QueueResumeRejected
                | Self::QueueResumeVerified
                | Self::QueueSelectRow
                | Self::QueueCopiedRow
                | Self::QueueCopyPartial
                | Self::ReviewElapsed
                | Self::SettingsInvalidValue
                | Self::SettingsInvalidNumber
        )
    }

    pub(super) fn protected(self) -> bool {
        matches!(
            self,
            Self::FanKitTrademark | Self::FanKitAgreement | Self::AppName | Self::AboutCopyright
        )
    }
}
