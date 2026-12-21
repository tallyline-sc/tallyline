// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One explicitly retained shop texture and its unconfirmed readings.

#[path = "shop_group.rs"]
mod group;

pub use group::ShopGroupCheck;

use crate::api::{Catalogue, ShellState};
use crate::attachment_controls;
use crate::attachment_image::AttachmentImage;
use crate::attachment_views;
use crate::catalogue::Message;
use crate::panel_reading::PanelReading;
use crate::reference_views;
use crate::shop_cards::{Card, ChoiceKey, NameHints, ShopCards};
use egui::Ui;
use std::sync::Arc;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::{CaptureId, TradeSide};
use tallyline_workflows::api::model::{
    CheckedShop, ScrollCoverage, ScrollGap, ShopContinuity, ShopSource,
};

#[derive(Default)]
pub(crate) struct Comparison {
    kept: Option<Arc<Kept>>,
    last: Option<LastComparison>,
}

impl Comparison {
    pub(crate) fn catalogue(&self) -> Option<&Arc<ReferenceSnapshot>> {
        Some(self.kept.as_ref()?.checked.catalogue())
    }
}

struct LastComparison {
    group: group::GroupPreview,
    source: ShopSource,
    choices: ChoiceKey,
    pair: Option<Pair>,
}

impl LastComparison {
    fn matches(&self, candidate: &Candidate<'_>) -> bool {
        self.source == candidate.source && self.choices.matches(candidate.cards)
    }
}

struct Kept {
    checked: Arc<CheckedShop>,
    source: ShopSource,
    image: Arc<AttachmentImage>,
    cards: ShopCards,
    terminal: String,
}

struct Candidate<'a> {
    checked: &'a Arc<CheckedShop>,
    source: ShopSource,
    image: &'a Arc<AttachmentImage>,
    cards: &'a ShopCards,
    terminal: &'a str,
}

#[derive(Clone)]
pub(crate) struct Pair {
    pub(crate) current: ShopSource,
    pub(crate) continuity: Arc<ShopContinuity>,
    hints: Arc<NameHints>,
    kept: Arc<Kept>,
}

impl Pair {
    pub(crate) fn retained(&self) -> ShopSource {
        self.kept.source
    }

    fn number(&self, id: CaptureId) -> Option<usize> {
        [self.current, self.retained()]
            .into_iter()
            .find(|source| source.capture() == id)
            .map(ShopSource::number)
    }

    pub(crate) fn show_coverage(&self, ui: &mut Ui, catalogue: &Catalogue) {
        match self.continuity.scroll() {
            ScrollCoverage::Unknown => {
                ui.label(catalogue.label(Message::ReviewGroupUnknown));
            }
            ScrollCoverage::Complete => {
                ui.label(catalogue.label(Message::QueueShopCovered));
            }
            ScrollCoverage::Gaps(gaps) => {
                for &gap in gaps {
                    if let Some(label) = self.gap(catalogue, gap) {
                        ui.label(label);
                    }
                }
            }
        }
        for source in [self.current, self.retained()] {
            if self.continuity.continues(source.capture()) {
                ui.label(catalogue.numbered(Message::QueueShopContinued, source.number()));
            }
        }
    }

    pub(crate) fn show_names(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
    ) {
        self.hints.show(ui, catalogue, snapshot, &self.continuity);
    }

    fn gap(&self, catalogue: &Catalogue, gap: ScrollGap) -> Option<String> {
        Some(match gap {
            ScrollGap::Before(id) => catalogue.numbered(Message::QueueShopBefore, self.number(id)?),
            ScrollGap::After(id) => catalogue.numbered(Message::QueueShopAfter, self.number(id)?),
            ScrollGap::Between(a, b) => {
                catalogue.gap(Message::QueueShopBetween, self.number(a)?, self.number(b)?)
            }
        })
    }

    pub(crate) fn image(&self) -> &AttachmentImage {
        &self.kept.image
    }

    pub(crate) fn matching_row(
        &self,
        cards: &ShopCards,
        snapshot: &ReferenceSnapshot,
        card: Card<'_>,
    ) -> Option<Card<'_>> {
        let id = card.identity()?;
        cards.unique(id, self.continuity.continues(self.current.capture()))?;
        let other = self
            .kept
            .cards
            .unique(id, self.continuity.continues(self.kept.source.capture()))?;
        snapshot.commodity(id)?;
        Some(other)
    }

    pub(crate) fn unpaired<'a>(
        &'a self,
        cards: &'a ShopCards,
        snapshot: &'a ReferenceSnapshot,
    ) -> impl Iterator<Item = (usize, Card<'a>)> {
        self.kept
            .cards
            .visible(self.continuity.continues(self.kept.source.capture()))
            .filter(move |&(_, card)| self.matching_row(cards, snapshot, card).is_none())
    }
}

impl ShellState {
    fn candidate(&self) -> Option<Candidate<'_>> {
        let target = self.captures.selected()?;
        let form = self.recovery.form.as_deref()?;
        let [_, shop] = &form.views;
        let (checked, selected) = form.readings.terminals.selection()?;
        let PanelReading::Ready(Some(review)) = &form.readings.shop else {
            return None;
        };
        let source =
            self.captures
                .queue()
                .reviewed_shop_source(target.id, checked.terminals(), selected)?;
        let terminal = self
            .references()
            .snapshot(source.environment())?
            .terminal(source.terminal())?;
        let text = terminal.text();
        let name = if text.display_name.is_empty() {
            &text.name
        } else {
            &text.display_name
        };
        Some(Candidate {
            checked,
            source,
            image: shop.image.as_ref()?,
            cards: &review.cards,
            terminal: name,
        })
    }

    pub(crate) fn shop_pair(&mut self) -> Option<Pair> {
        let kept = self.comparison.kept.as_ref()?;
        let candidate = self.candidate()?;
        if let Some(last) = &self.comparison.last
            && last.matches(&candidate)
        {
            return last.pair.clone();
        }
        let current = candidate.source;
        let continuity =
            current.continuity(&candidate.cards.preview, kept.source, &kept.cards.preview)?;
        let mut hints = NameHints::default();
        for (source, cards) in [(current, candidate.cards), (kept.source, &kept.cards)] {
            hints.observe(cards, continuity.continues(source.capture()));
        }
        let pair = Pair {
            current,
            kept: Arc::clone(kept),
            hints: Arc::new(hints),
            continuity: Arc::new(continuity),
        };
        self.comparison.last = Some(candidate.worksheet(Some(pair.clone())));
        Some(pair)
    }

    fn discard_changed_source(&mut self) {
        let Some(kept) = &self.comparison.kept else {
            return;
        };
        if (self.recovery.form.is_some() || self.recovery.invalidates_preview())
            && self
                .captures
                .selected()
                .is_some_and(|target| target.id == kept.source.capture())
            && self
                .candidate()
                .is_none_or(|candidate| !candidate.same_preview(kept))
        {
            self.comparison = Comparison::default();
        }
    }

    pub(crate) fn show_comparison(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: tallyline_egui::Theme,
    ) {
        self.discard_changed_source();
        let available = self.candidate();
        let key = if let Some(kept) = &self.comparison.kept {
            kept.summary(ui, catalogue);
            if let Some(candidate) = &available
                && candidate.source.capture() != kept.source.capture()
                && !candidate.source.can_compare(kept.source)
            {
                attachment_controls::status(ui, catalogue, Message::QueueShopSeparate);
            }
            Message::QueueShopClear
        } else if available.is_some() {
            ui.label(catalogue.label(Message::QueueShopReviewOptions));
            Message::QueueShopPin
        } else {
            if let Some(form) = self.recovery.form.as_deref()
                && matches!(&form.readings.shop, PanelReading::Ready(Some(shop)) if !shop.is_empty())
                && !form.readings.pending()
            {
                ui.label(catalogue.label(Message::QueueShopReviewNeeds));
            }
            self.comparison.last = None;
            return;
        };
        let button = attachment_controls::button(ui, catalogue, Message::QueueShopPin, key, true);
        if button.clicked() {
            self.comparison = Comparison {
                kept: match &self.comparison.kept {
                    None => available.map(|candidate| Arc::new(candidate.retain())),
                    Some(_) => None,
                },
                last: None,
            };
            crate::shell::wake_up(ui.ctx());
            return;
        }
        if self.comparison.kept.is_none()
            && let Some(candidate) = available
            && self
                .comparison
                .last
                .as_ref()
                .is_none_or(|last| !last.matches(&candidate))
        {
            self.comparison.last = Some(candidate.worksheet(None));
        }
        self.show_shop_group(ui, catalogue, theme);
    }
}

impl Candidate<'_> {
    fn worksheet(&self, pair: Option<Pair>) -> LastComparison {
        LastComparison {
            group: group::GroupPreview::default(),
            source: self.source,
            choices: self.cards.key(),
            pair,
        }
    }

    fn same_preview(&self, kept: &Kept) -> bool {
        self.source == kept.source
            && self.cards.unchanged(&kept.cards)
            && Arc::ptr_eq(self.image, &kept.image)
    }

    fn retain(self) -> Kept {
        Kept {
            checked: Arc::clone(self.checked),
            source: self.source,
            image: Arc::clone(self.image),
            cards: self.cards.clone(),
            terminal: self.terminal.to_owned(),
        }
    }
}

impl Kept {
    fn summary(&self, ui: &mut Ui, catalogue: &Catalogue) {
        let side = match self.source.side() {
            TradeSide::Buy => Message::ManualBuy,
            TradeSide::Sell => Message::ManualSell,
        };
        let label = catalogue.kept_shop(
            self.source.number(),
            &self.terminal,
            side,
            &attachment_views::format_precise_time(self.source.time().timestamp(), catalogue),
        );
        let notice = ui.label(tallyline_egui::TypeStyle::HEADING_3.text(label));
        ui.ctx().accesskit_node_builder(notice.id, |node| {
            node.set_live(egui::accesskit::Live::Polite)
        });
        ui.label(format!(
            "{} · {} · {} {}",
            reference_views::channel_name(self.source.channel(), catalogue),
            reference_views::environment_name(self.source.environment(), catalogue),
            catalogue.label(Message::ReferenceId),
            self.source.terminal().0,
        ));
    }
}
