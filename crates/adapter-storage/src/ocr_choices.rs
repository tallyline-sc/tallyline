// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reconstructs card selections without making a fresh recognition or release decision.

use crate::api::StorageError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Display;
use std::str::FromStr;
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, PricePerScu, ScuQuantity};
use tallyline_workflows::api::model::{
    DraftEvidence, OcrCard, OcrChoices, OcrField, OcrPage, OcrSource, ShopValue,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Row {
    commodity: u32,
    sources: Vec<Source>,
    price: Decision,
    stock: Decision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sizes: Option<Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status: Option<std::num::NonZeroU8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    capture: [u8; 32],
    card: usize,
}

impl From<OcrSource> for Source {
    fn from(source: OcrSource) -> Self {
        Self {
            capture: *source.capture.as_sha256(),
            card: source.card,
        }
    }
}

impl Source {
    fn resolve<'a>(
        self,
        sources: &HashMap<CaptureId, &'a OcrCard>,
    ) -> Result<(OcrSource, &'a OcrCard), StorageError> {
        let capture = CaptureId::from_sha256(self.capture);
        let card = sources
            .get(&capture)
            .filter(|item| item.index == self.card)
            .ok_or(StorageError::InvalidCache)?;
        Ok((
            OcrSource {
                capture,
                card: self.card,
            },
            card,
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Decision {
    Empty,
    Typed(String),
    Reading(Source),
}

fn original<T: Copy>(value: ShopValue<T>) -> OcrField<T> {
    OcrField {
        source: value.source().map(|source| OcrSource {
            capture: source.capture(),
            card: source.card_index(),
        }),
        value: value.value(),
    }
}

fn choice<T: Display>(value: Option<OcrField<T>>) -> Decision {
    let Some(value) = value else {
        return Decision::Empty;
    };
    match value.source {
        Some(source) => Decision::Reading(source.into()),
        None => Decision::Typed(value.value.to_string()),
    }
}

pub(crate) fn encode(draft: &DraftEvidence) -> Vec<Row> {
    draft
        .review()
        .observations()
        .iter()
        .filter_map(|row| {
            let id = row.name().unique()?;
            Some(Row {
                commodity: id.0,
                sources: row
                    .cards()
                    .iter()
                    .map(|card| Source {
                        capture: *card.source().capture().as_sha256(),
                        card: card.source().card_index(),
                    })
                    .collect(),
                price: choice(draft.price(id).map(original)),
                stock: choice(draft.stock(id).map(original)),
                sizes: None,
                status: None,
            })
        })
        .collect()
}

pub(crate) fn partition(choices: &BTreeMap<CommodityId, OcrChoices>) -> Vec<Row> {
    choices
        .iter()
        .map(|(id, row)| Row {
            commodity: id.0,
            sources: row.sources.iter().copied().map(Source::from).collect(),
            price: choice(row.price),
            stock: choice(row.stock),
            sizes: row.sizes.map(Source::from),
            status: row.status,
        })
        .collect()
}

pub(crate) fn update(
    rows: &mut [Row],
    choices: &BTreeMap<CommodityId, OcrChoices>,
) -> Result<(), StorageError> {
    for row in rows {
        let values = choices
            .get(&CommodityId(row.commodity))
            .ok_or(StorageError::InvalidCache)?;
        row.price = choice(values.price);
        row.stock = choice(values.stock);
        row.status = values.status;
        row.sizes = values.sizes.map(Source::from);
    }
    Ok(())
}

fn restore<T: Display + FromStr>(
    decision: Decision,
    sources: &HashMap<CaptureId, &OcrCard>,
    literal: impl FnOnce(&OcrCard) -> Option<T>,
) -> Result<Option<OcrField<T>>, StorageError> {
    let field = match decision {
        Decision::Empty => return Ok(None),
        Decision::Typed(text) => {
            let value = text.parse::<T>().map_err(|_| StorageError::InvalidCache)?;
            if value.to_string() != text {
                return Err(StorageError::InvalidCache);
            }
            OcrField {
                value,
                source: None,
            }
        }
        Decision::Reading(reading) => {
            let (source, original) = reading.resolve(sources)?;
            OcrField {
                value: literal(original).ok_or(StorageError::InvalidCache)?,
                source: Some(source),
            }
        }
    };
    Ok(Some(field))
}

fn resolve<'a>(
    id: CommodityId,
    sources: &[Source],
    pages: &HashMap<CaptureId, &'a OcrPage>,
) -> Result<HashMap<CaptureId, &'a OcrCard>, StorageError> {
    if id.0 == 0 || sources.is_empty() || sources.len() > pages.len() {
        return Err(StorageError::InvalidCache);
    }
    let mut matched = HashMap::new();
    for source in sources {
        let capture = CaptureId::from_sha256(source.capture);
        let page = pages.get(&capture).ok_or(StorageError::InvalidCache)?;
        let card = page
            .cards
            .iter()
            .find(|item| item.index == source.card)
            .ok_or(StorageError::InvalidCache)?;
        if card.commodity() != Some(id) || matched.insert(capture, card).is_some() {
            return Err(StorageError::InvalidCache);
        }
    }
    Ok(matched)
}

pub(crate) fn decode(
    rows: Vec<Row>,
    pages: &[OcrPage],
) -> Result<BTreeMap<CommodityId, OcrChoices>, StorageError> {
    let pages: HashMap<_, _> = pages
        .iter()
        .map(|page| (page.image.origin().id, page))
        .collect();
    let mut choices = BTreeMap::new();
    for row in rows {
        let id = CommodityId(row.commodity);
        let sources = resolve(id, &row.sources, &pages)?;
        let price = restore::<PricePerScu>(row.price, &sources, OcrCard::selectable_price)?;
        let stock = restore::<ScuQuantity>(row.stock, &sources, OcrCard::selectable_stock)?;
        let sizes = if let Some(reading) = row.sizes {
            let (source, original) = reading.resolve(&sources)?;
            original
                .row
                .sizes
                .value
                .as_ref()
                .ok_or(StorageError::InvalidCache)?;
            Some(source)
        } else {
            None
        };
        let sources = row
            .sources
            .into_iter()
            .map(|source| OcrSource {
                capture: CaptureId::from_sha256(source.capture),
                card: source.card,
            })
            .collect();
        if price.is_some_and(|field| field.value.is_zero())
            || choices
                .insert(
                    id,
                    OcrChoices {
                        sources,
                        price,
                        stock,
                        sizes,
                        status: row.status,
                    },
                )
                .is_some()
        {
            return Err(StorageError::InvalidCache);
        }
    }
    Ok(choices)
}
