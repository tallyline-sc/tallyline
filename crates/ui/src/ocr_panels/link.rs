// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resolves a saved field to its masked page and original card.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::shop_fields::Field;
use tallyline_workflows::api::model::{OcrCard, OcrDraft, OcrPanelKey, OcrSource};

pub(crate) struct Jump {
    pub(crate) page: usize,
    pub(crate) key: OcrPanelKey,
    pub(crate) detail: Option<Field>,
}

pub(crate) struct Link<'a> {
    pub(crate) page: usize,
    pub(crate) key: OcrPanelKey,
    pub(crate) card: &'a OcrCard,
}

pub(crate) fn origin<'a>(
    catalogue: &Catalogue,
    draft: &'a OcrDraft,
    source: OcrSource,
) -> (String, Option<Link<'a>>) {
    let page = draft
        .pages
        .iter()
        .enumerate()
        .find(|(_, page)| page.image.origin().id == source.capture);
    let (Some((index, page)), Some(number)) = (page, source.card.checked_add(1)) else {
        return (catalogue.label(Message::HomeOcrError).to_owned(), None);
    };
    let label = catalogue.gap(Message::HomeOcrSource, index + 1, number);
    let link = page
        .cards
        .iter()
        .find(|card| card.index == source.card)
        .map(|card| Link {
            page: index,
            key: OcrPanelKey::new(draft.id, page),
            card,
        });
    (label, link)
}
