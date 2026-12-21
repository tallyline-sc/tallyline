// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The application only evaluates embedded, reviewed Fluent resources.

use super::{Message, TemplateArea};
use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use fluent_syntax::ast::Entry;
use std::collections::BTreeMap;
use std::io;

macro_rules! areas {
    ($($name:literal),+ $(,)?) => {
        pub(super) const ENGLISH: &[&str] = &[
            $(include_str!(concat!("../../languages/en-GB/", $name))),+
        ];
        pub(super) const GERMAN: &[&str] = &[
            $(include_str!(concat!("../../languages/de-DE/", $name))),+
        ];
        const FILES: &[&str] = &[$($name),+];
    };
}

areas!(
    "about.ftl",
    "action.ftl",
    "app.ftl",
    "attachment.ftl",
    "credentials.ftl",
    "fan_kit.ftl",
    "feedback.ftl",
    "gallery.ftl",
    "home.ftl",
    "instance.ftl",
    "manual.ftl",
    "menu.ftl",
    "onboarding.ftl",
    "queue.ftl",
    "reference.ftl",
    "release.ftl",
    "review.ftl",
    "settings.ftl",
    "shell.ftl",
    "status.ftl",
    "update.ftl",
    "witness.ftl",
);

/// Returns only the embedded Fluent areas in template order.
pub fn template_areas() -> impl Iterator<Item = TemplateArea> {
    FILES
        .iter()
        .copied()
        .zip(ENGLISH.iter().copied())
        .map(|(name, source)| TemplateArea { name, source })
}

/// Returns the commented British English sources, project licence and final template manifest.
pub fn language_template() -> impl Iterator<Item = (&'static str, &'static str)> {
    template_areas()
        .map(|area| (area.name, area.source))
        .chain([
            ("LICENSE", include_str!("../../../../LICENSE")),
            (
                "language.toml",
                include_str!("../../languages/en-GB/language.toml"),
            ),
        ])
}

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
            Self::FeedbackRestoreRequired
                | Self::FeedbackNewerDatabaseWithBackup
                | Self::HomeDraft
                | Self::HomeOcrOpen
                | Self::HomeOcrOrderPosition
                | Self::HomeOcrOrderSource
                | Self::HomeOcrSplitPosition
                | Self::HomeOcrSplitCount
                | Self::HomeOcrSplitLast
                | Self::HomeOcrSplitFirst
                | Self::HomeOcrSplitDone
                | Self::HomeOcrCombineUse
                | Self::HomeOcrCombineUnique
                | Self::HomeOcrCombineSelected
                | Self::HomeOcrCombineSummary
                | Self::HomeOcrCombineSave
                | Self::HomeOcrCombineDone
                | Self::HomeOcrMergeCandidate
                | Self::HomeOcrMergeAsk
                | Self::HomeOcrMergePages
                | Self::HomeOcrMergeEarliest
                | Self::HomeOcrMergePosition
                | Self::HomeOcrMergeSizes
                | Self::HomeOcrMergeMissing
                | Self::HomeOcrClose
                | Self::HomeOcrPage
                | Self::HomeOcrFindingPage
                | Self::HomeOcrSaved
                | Self::HomeOcrObserved
                | Self::HomeOcrEarlier
                | Self::HomeOcrAgeUntil
                | Self::HomeOcrTarget
                | Self::HomeOcrVersionSaved
                | Self::HomeOcrVersionProvisional
                | Self::HomeOcrVersionChanged
                | Self::HomeOcrVersionUse
                | Self::HomeOcrVersionSelected
                | Self::HomeOcrVersionObsolete
                | Self::HomeOcrVersionResolved
                | Self::HomeOcrCompared
                | Self::HomeOcrCoverage
                | Self::HomeOcrAssortment
                | Self::HomeOcrEmptySide
                | Self::HomeOcrSideFinding
                | Self::HomeOcrCommodity
                | Self::HomeOcrSizesOmitted
                | Self::HomeOcrSizeLimit
                | Self::HomeOcrUsePrice
                | Self::HomeOcrUseStock
                | Self::HomeOcrUseSizes
                | Self::HomeOcrOmitSizes
                | Self::HomeOcrSelectedSizes
                | Self::HomeOcrPriceSource
                | Self::HomeOcrStockSource
                | Self::HomeOcrEditPrice
                | Self::HomeOcrEditStock
                | Self::HomeOcrNewPrice
                | Self::HomeOcrNewStock
                | Self::HomeOcrSourceFailed
                | Self::HomeOcrArea
                | Self::HomeOcrSource
                | Self::HomeOcrRow
                | Self::HomeOcrSourcePosition
                | Self::HomeOcrCardPosition
                | Self::HomeOcrOriginalId
                | Self::HomeOcrSelectedId
                | Self::HomeOcrShowSource
                | Self::HomeOcrHideSource
                | Self::HomeOcrRetrySource
                | Self::ManualResume
                | Self::ManualInvalidPrice
                | Self::ManualInvalidStock
                | Self::ManualInvalidStatus
                | Self::ManualStatusUnavailable
                | Self::ManualSizesOmitted
                | Self::ManualSizesReference
                | Self::ManualTakeoverCommodity
                | Self::MenuPanelSummary
                | Self::MenuPanelOpen
                | Self::MenuPanelPending
                | Self::MenuPanelUnassigned
                | Self::MenuConnectionLevels
                | Self::MenuConnectionRejected
                | Self::MenuConnectionInvalid
                | Self::MenuConnectionNonJson
                | Self::MenuConnectionTooLarge
                | Self::MenuConnectionInterrupted
                | Self::MenuConnectionRedirect
                | Self::ReviewChoiceAction
                | Self::ReviewWorkingDeviations
                | Self::ReviewWorkingPrice
                | Self::ReviewWorkingStock
                | Self::ReviewCardPosition
                | Self::ReviewCardPrice
                | Self::ReviewCardStock
                | Self::HomeOcrEditStatus
                | Self::HomeOcrHideStatus
                | Self::HomeOcrClearStatus
                | Self::ReviewCardStatus
                | Self::ReviewCardStatusIssue
                | Self::ReviewStatusSaveFailed
                | Self::ReviewCardPriceIssue
                | Self::ReviewCardStockIssue
                | Self::ReviewGroupBefore
                | Self::ReviewGroupAfter
                | Self::ReviewGroupBetween
                | Self::ReviewGroupPartial
                | Self::ReviewGroupRepeated
                | Self::ReviewGroupEntered
                | Self::ReviewGroupUnobserved
                | Self::ReviewGroupOpposite
                | Self::ReviewGroupUnexpected
                | Self::ReviewGroupUnverified
                | Self::ReviewNewPrice
                | Self::ReviewSaveFailed
                | Self::ReviewStockSaveFailed
                | Self::ReviewNewStatus
                | Self::ReviewNewStock
                | Self::ReleaseBlockedRow
                | Self::QueueOverview
                | Self::QueueUnknownNotice
                | Self::QueueRejectedReviewNotice
                | Self::QueueRejectedCaptureNotice
                | Self::QueueDismissRejection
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
                | Self::QueueCaptureScanSummary
                | Self::QueueCaptureCount
                | Self::QueueShopRow
                | Self::QueueShopCommodity
                | Self::QueueShopCandidate
                | Self::QueueShopPrice
                | Self::QueueShopQuantity
                | Self::QueueShopSizes
                | Self::QueueShopRegion
                | Self::QueueShopKept
                | Self::QueueShopSource
                | Self::QueueShopUnpaired
                | Self::QueueShopContinued
                | Self::QueueShopBefore
                | Self::QueueShopAfter
                | Self::QueueShopBetween
                | Self::QueueGroupImage
                | Self::QueueSaveReport
                | Self::QueueJoinCompare
                | Self::QueueJoinValue
                | Self::QueueJoinSummary
                | Self::QueueJoinSave
                | Self::QueueJoinDone
                | Self::QueueCaptureTitle
                | Self::QueueCapturePending
                | Self::HomeImports
                | Self::QueueCaptureChoiceSaving
                | Self::QueueCaptureChoiceUndelivered
                | Self::QueueCaptureChoiceUncertain
                | Self::QueueTimeExpired
                | Self::QueueTimeSaving
                | Self::QueueTimeUndelivered
                | Self::QueueTimeUncertain
                | Self::QueueCapturePosition
                | Self::QueueCaptureConflict
                | Self::QueueCaptureChoose
                | Self::QueueCaptureReady
                | Self::QueueCaptureCertain
                | Self::QueueCaptureProvisional
                | Self::QueueCaptureUncertain
                | Self::QueueCapturePatch
                | Self::QueueToneAnnouncement
                | Self::QueueToneFolder
                | Self::QueueToneHideFolder
                | Self::SettingsFolderChannel
                | Self::SettingsFolderDestination
                | Self::SettingsFolderTarget
                | Self::SettingsFolderCounts
                | Self::SettingsFolderBound
                | Self::SettingsFolderOldest
                | Self::SettingsFolderUncertain
                | Self::SettingsFolderIssues
                | Self::SettingsFolderStatus
                | Self::SettingsFolderCheck
                | Self::QueueRetryObserved
                | Self::QueueRetryAction
                | Self::QueueRetryRunning
                | Self::QueueRetryCancel
                | Self::SettingsFolderImport
                | Self::SettingsFolderCancel
                | Self::SettingsFolderImporting
                | Self::SettingsFolderCancelCheck
                | Self::SettingsFolderShow
                | Self::SettingsFolderHide
                | Self::SettingsFolderLocation
                | Self::SettingsFolderDeactivated
                | Self::SettingsFolderActivated
                | Self::SettingsFolderEditFilters
                | Self::SettingsFolderFilters
                | Self::SettingsFolderApplyFilters
                | Self::SettingsFolderCancelFilters
                | Self::SettingsFolderAppliedFilters
                | Self::SettingsFolderEditChannel
                | Self::SettingsFolderEntry
                | Self::SettingsFolderEnable
                | Self::SettingsFolderDisable
                | Self::SettingsFolderRemove
                | Self::SettingsInvalidValue
                | Self::SettingsInvalidNumber
                | Self::SettingsVersionSaved
        )
    }

    pub(super) fn protected(self) -> bool {
        matches!(
            self,
            Self::FanKitTrademark
                | Self::FanKitAgreement
                | Self::AppName
                | Self::AboutCopyright
                | Self::AboutWarranty
                | Self::AboutUnofficial
                | Self::SettingsLanguageEnglish
                | Self::SettingsLanguageGerman
        )
    }
}
