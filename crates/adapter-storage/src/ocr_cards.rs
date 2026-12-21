// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed card evidence with exact raster coordinates and no detector text.

use crate::api::StorageError;
use crate::ocr_corners::Corners;
use crate::ocr_numbers::{self, Numbers};
use crate::submission_request_document::SideDocument;
use serde::{Deserialize, Serialize};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize};
use tallyline_workflows::api::model::{
    DraftPage, FieldMatch, NameDecision, OcrCard, ShopChoice, ShopField, ShopPreviewRow, ShopRegion,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Name {
    Unique(u32),
    Ambiguous(Vec<u32>),
    Unmatched,
    LimitExceeded,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Choice {
    Pending,
    Selected(u32),
    Excluded,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Card {
    side: Option<SideDocument>,
    name: Name,
    choice: Choice,
    name_boxes: Vec<Corners>,
    sizes: Option<Vec<u32>>,
    size_box: Corners,
    numbers: Numbers,
    price_heights: Vec<Option<u32>>,
    stock_heights: Vec<Option<u32>>,
}

pub(crate) fn encode(page: &DraftPage) -> Result<Vec<Card>, StorageError> {
    page.cards()
        .map(|(index, row, choice)| {
            let numbers = page.numbers(index).ok_or(StorageError::InvalidCache)?;
            let [strip] = row.sizes.regions.as_slice() else {
                return Err(StorageError::InvalidCache);
            };
            let name = match &row.commodity.value {
                NameDecision::Unique(id) => Name::Unique(id.0),
                NameDecision::Ambiguous(ids) => {
                    Name::Ambiguous(ids.iter().map(|id| id.0).collect())
                }
                NameDecision::Unmatched => Name::Unmatched,
                NameDecision::LimitExceeded => Name::LimitExceeded,
            };
            Ok(Card {
                side: row.side.map(Into::into),
                name,
                choice: match choice {
                    ShopChoice::Pending => Choice::Pending,
                    ShopChoice::Selected(id) => Choice::Selected(id.0),
                    ShopChoice::Excluded => Choice::Excluded,
                },
                name_boxes: row
                    .commodity
                    .regions
                    .iter()
                    .map(|r| r.corners().into())
                    .collect(),
                sizes: row
                    .sizes
                    .value
                    .as_ref()
                    .map(|sizes| sizes.iter().map(|s| s.scu()).collect()),
                size_box: strip.corners().into(),
                numbers: ocr_numbers::encode(numbers),
                price_heights: row
                    .price
                    .regions
                    .iter()
                    .map(ShopRegion::digit_height)
                    .collect(),
                stock_heights: row
                    .quantity
                    .regions
                    .iter()
                    .map(ShopRegion::digit_height)
                    .collect(),
            })
        })
        .collect()
}

fn restore_name(name: Name, choice: Choice) -> Result<(NameDecision, ShopChoice), StorageError> {
    let name = match name {
        Name::Unique(id) if id != 0 => NameDecision::Unique(CommodityId(id)),
        Name::Ambiguous(ids) if !ids.is_empty() && !ids.contains(&0) => {
            let unique: std::collections::HashSet<_> = ids.iter().collect();
            if unique.len() != ids.len() {
                return Err(StorageError::InvalidCache);
            }
            NameDecision::Ambiguous(ids.into_iter().map(CommodityId).collect())
        }
        Name::Unmatched => NameDecision::Unmatched,
        Name::LimitExceeded => NameDecision::LimitExceeded,
        Name::Unique(_) | Name::Ambiguous(_) => return Err(StorageError::InvalidCache),
    };
    let choice = match (choice, &name) {
        (Choice::Pending, _) => ShopChoice::Pending,
        (Choice::Selected(id), NameDecision::Ambiguous(ids)) if ids.contains(&CommodityId(id)) => {
            ShopChoice::Selected(CommodityId(id))
        }
        (Choice::Excluded, original) if original.unique().is_none() => ShopChoice::Excluded,
        (Choice::Excluded | Choice::Selected(_), _) => return Err(StorageError::InvalidCache),
    };
    Ok((name, choice))
}

fn regions<T>(
    field: &FieldMatch<T>,
    heights: Vec<Option<u32>>,
    dimensions: [u32; 2],
) -> Result<Vec<ShopRegion>, StorageError> {
    let candidates = match field {
        FieldMatch::Missing => &[][..],
        FieldMatch::Single(candidate) => std::slice::from_ref(candidate),
        FieldMatch::Ambiguous(candidates) => candidates.as_slice(),
    };
    if candidates.len() != heights.len() {
        return Err(StorageError::InvalidCache);
    }
    candidates
        .iter()
        .zip(heights)
        .map(|(candidate, height)| {
            ShopRegion::new(candidate.corners, height, dimensions).ok_or(StorageError::InvalidCache)
        })
        .collect()
}

fn sizes(values: Vec<u32>) -> Result<Vec<ContainerSize>, StorageError> {
    let sizes = values
        .into_iter()
        .map(ContainerSize::from_scu)
        .collect::<Option<Vec<_>>>()
        .ok_or(StorageError::InvalidCache)?;
    if sizes.is_empty()
        || !ContainerSize::ALL
            .windows(sizes.len())
            .any(|run| run == sizes)
    {
        return Err(StorageError::InvalidCache);
    }
    Ok(sizes)
}

pub(crate) fn decode(card: Card, dimensions: [u32; 2]) -> Result<OcrCard, StorageError> {
    let numbers = ocr_numbers::decode(card.numbers, dimensions)?;
    let region = |corners: Corners| {
        ShopRegion::new(corners.points(), None, dimensions).ok_or(StorageError::InvalidCache)
    };
    let (name, choice) = restore_name(card.name, card.choice)?;
    let row = ShopPreviewRow {
        side: card.side.map(Into::into),
        commodity: ShopField {
            value: name,
            regions: card
                .name_boxes
                .into_iter()
                .map(region)
                .collect::<Result<_, _>>()?,
        },
        sizes: ShopField {
            value: card.sizes.map(sizes).transpose()?,
            regions: vec![region(card.size_box)?],
        },
        price: ShopField {
            value: numbers.literal_price(),
            regions: regions(&numbers.price, card.price_heights, dimensions)?,
        },
        quantity: ShopField {
            value: numbers.literal_quantity(),
            regions: regions(&numbers.quantity, card.stock_heights, dimensions)?,
        },
    };
    Ok(OcrCard {
        index: numbers.card_index,
        row,
        choice,
        numbers,
    })
}
