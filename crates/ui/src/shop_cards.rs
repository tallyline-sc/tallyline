// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session choices tied to immutable rows from one shop check.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::catalogue::Message;
use egui::Ui;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::{Arc, Weak};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{
    NameDecision, ShopChoice as Choice, ShopContinuity, ShopPreview, ShopPreviewRow,
};

#[derive(Clone)]
pub(crate) struct ShopCards {
    pub(crate) preview: Arc<ShopPreview>,
    pub(crate) choices: Arc<[Choice]>,
}

#[derive(Clone, Copy)]
pub(crate) struct Card<'a> {
    pub(crate) row: &'a ShopPreviewRow,
    choice: Choice,
}

impl ShopCards {
    pub(crate) fn new(preview: ShopPreview) -> Self {
        Self {
            choices: vec![Choice::Pending; preview.candidates().len()].into(),
            preview: Arc::new(preview),
        }
    }

    pub(crate) fn key(&self) -> ChoiceKey {
        ChoiceKey(Arc::downgrade(&self.choices))
    }

    pub(crate) fn unchanged(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.preview, &other.preview) && self.choices == other.choices
    }

    pub(crate) fn visible(&self, continued: bool) -> impl Iterator<Item = (usize, Card<'_>)> {
        let rows = self.preview.candidates();
        let hidden = if continued {
            0
        } else {
            rows.len() - self.preview.local_rows().len()
        };
        rows.iter()
            .zip(self.choices.iter())
            .map(|(row, &choice)| Card { row, choice })
            .enumerate()
            .skip(hidden)
    }

    pub(crate) fn unique(&self, id: CommodityId, continued: bool) -> Option<Card<'_>> {
        let mut matches = self
            .visible(continued)
            .map(|(_, card)| card)
            .filter(|card| {
                if let (Choice::Pending, NameDecision::Ambiguous(ids)) =
                    (card.choice, &card.row.commodity.value)
                {
                    ids.contains(&id)
                } else {
                    card.identity() == Some(id)
                }
            });
        let card = matches.next()?;
        (card.identity() == Some(id) && matches.next().is_none()).then_some(card)
    }

    pub(crate) fn choose(&mut self, index: usize, cmd: Pick) {
        if let Some(choice) = Arc::make_mut(&mut self.choices).get_mut(index) {
            *choice = cmd.0;
        }
    }
}

/// Every shop starts with its own choices. Editing a shared slice detaches its key.
pub(crate) struct ChoiceKey(Weak<[Choice]>);

impl ChoiceKey {
    pub(crate) fn matches(&self, cards: &ShopCards) -> bool {
        self.0.ptr_eq(&cards.key().0)
    }
}

/// Comparison hints follow session choices, including exclusions and reopened names.
#[derive(Default)]
pub(crate) struct NameHints {
    whole: BTreeSet<CommodityId>,
    repeated: BTreeSet<CommodityId>,
    ambiguous: bool,
    unbounded: bool,
}

impl NameHints {
    pub(crate) fn observe(&mut self, cards: &ShopCards, continued: bool) {
        let mut page = BTreeSet::new();
        let mut decided = 0;
        for (_, card) in cards.visible(continued) {
            if card.choice != Choice::Pending
                && matches!(&card.row.commodity.value, NameDecision::Ambiguous(ids) if !ids.is_empty())
            {
                decided += 1;
            }
            if let Some(id) = card.identity() {
                if !page.insert(id) {
                    self.repeated.insert(id);
                }
            } else if card.choice == Choice::Pending
                && !matches!(&card.row.commodity.value, NameDecision::Ambiguous(ids) if !ids.is_empty())
            {
                self.unbounded = true;
            }
        }
        self.ambiguous |= cards.preview.ambiguous_names() > decided;
        self.whole.extend(page);
    }

    pub(crate) fn show(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
        continuity: &ShopContinuity,
    ) {
        let names = continuity.name_uncertainty();
        for (needed, message) in [
            (names.clipped, Message::ReviewGroupClipped),
            (
                self.unbounded || names.unbounded,
                Message::ReviewGroupUnbounded,
            ),
            (self.ambiguous, Message::ReviewGroupAmbiguous),
        ] {
            if needed {
                ui.label(catalogue.label(message));
            }
        }
        let mut show = |message, id| {
            let name = snapshot.commodity(id).map(|good| good.name());
            let label = crate::group_review::commodity_label(id, name);
            ui.label(catalogue.group_good(message, &label));
        };
        for &id in continuity.partial_only() {
            if !self.whole.contains(&id) {
                show(Message::ReviewGroupPartial, id);
            }
        }
        for &id in &self.repeated {
            show(Message::ReviewGroupRepeated, id);
        }
    }
}

pub(crate) struct Pick(Choice);

impl Card<'_> {
    pub(crate) fn identity(self) -> Option<CommodityId> {
        match self.choice {
            Choice::Pending => self.row.commodity.value.unique(),
            Choice::Selected(id) => Some(id),
            Choice::Excluded => None,
        }
    }

    pub(crate) fn name<'a>(
        self,
        snapshot: &'a ReferenceSnapshot,
        catalogue: &'a Catalogue,
    ) -> Cow<'a, str> {
        if self.choice == Choice::Excluded {
            return Cow::Borrowed(catalogue.label(Message::QueueShopExcluded));
        }
        let Some(good) = self.identity().and_then(|id| snapshot.commodity(id)) else {
            return Cow::Borrowed(catalogue.label(Message::QueueShopUnknown));
        };
        match self.choice {
            Choice::Selected(id) => Cow::Owned(catalogue.shop_candidate(good.name(), id)),
            Choice::Pending | Choice::Excluded => Cow::Borrowed(good.name()),
        }
    }

    pub(crate) fn options(
        self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        snapshot: &ReferenceSnapshot,
        start: &mut usize,
    ) -> Option<Pick> {
        let ids = match &self.row.commodity.value {
            NameDecision::Unique(_) => return None,
            NameDecision::Ambiguous(ids) => ids.as_slice(),
            NameDecision::LimitExceeded | NameDecision::Unmatched => &[],
        };
        if !ids.is_empty() {
            ui.label(catalogue.label(Message::QueueShopPick));
        }
        let mut picked = None;
        let mut page = crate::shop_options::Page::show(
            ui,
            catalogue,
            start,
            ids,
            [Message::QueueShopPrevious, Message::QueueShopNext],
        );
        for &id in page.options {
            let Some(good) = snapshot.commodity(id) else {
                continue;
            };
            let label = catalogue.shop_candidate(good.name(), id);
            let option = Choice::Selected(id);
            if page.choose(ui, &label, self.choice == option) {
                picked = Some(Pick(option));
            }
        }
        let (key, action) = if self.choice == Choice::Pending {
            (Message::QueueShopExclude, Choice::Excluded)
        } else {
            (Message::QueueShopReopen, Choice::Pending)
        };
        if attachment_controls::named_action(ui, catalogue, Message::QueueShopExclude, key, true) {
            picked = Some(Pick(action));
        }
        picked
    }
}
