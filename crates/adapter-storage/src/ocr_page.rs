// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact source documents for the ordered pages of an OCR Draft.

use crate::api::StorageError;
use crate::ocr_cards::{self, Card};
use crate::processed_files::assignment;
use serde::{Deserialize, Serialize};
use tallyline_capture::api::model::ImportedCapture;
use tallyline_game::api::model::{GameVersion, VersionAtCapture};
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::CaptureId;
use tallyline_workflows::api::model::{DraftPage, ManualPanels, OcrPage, OcrVersion};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    image: assignment::Document,
    version: Version,
    dimensions: [u32; 2],
    shop: [[u32; 2]; 4],
    location: [[u32; 2]; 4],
    header_bottom: u32,
    cards: Vec<Card>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Version {
    Unknown,
    Certain(String),
    Provisional(String),
    Uncertain(String, Option<String>),
}

impl From<OcrVersion> for Version {
    fn from(value: OcrVersion) -> Self {
        match value {
            OcrVersion::Unknown => Self::Unknown,
            OcrVersion::Certain(label) => Self::Certain(label),
            OcrVersion::Provisional(label) => Self::Provisional(label),
            OcrVersion::Uncertain(label, other) => Self::Uncertain(label, other),
        }
    }
}

fn label(value: String) -> Result<String, StorageError> {
    GameVersion::new(&value).map_err(|_| StorageError::InvalidCache)?;
    Ok(value)
}

impl Version {
    pub(crate) fn decode(self) -> Result<OcrVersion, StorageError> {
        Ok(match self {
            Self::Unknown => OcrVersion::Unknown,
            Self::Certain(text) => OcrVersion::Certain(label(text)?),
            Self::Provisional(text) => OcrVersion::Provisional(label(text)?),
            Self::Uncertain(text, other) => {
                OcrVersion::Uncertain(label(text)?, other.map(label).transpose()?)
            }
        })
    }
}

pub(crate) fn encode(
    page: &DraftPage,
    image: ImportedCapture,
    version: VersionAtCapture<'_>,
) -> Result<String, StorageError> {
    let source = page
        .panels()
        .source_geometry()
        .ok_or(StorageError::InvalidCache)?;
    let document = Document {
        image: assignment::document(image)?,
        version: OcrVersion::from(version).into(),
        dimensions: source.dimensions(),
        shop: source.shop(),
        location: source.location(),
        header_bottom: source.header_bottom(),
        cards: ocr_cards::encode(page)?,
    };
    serde_json::to_string(&document).map_err(|_| StorageError::InvalidCache)
}

pub(crate) fn decode(
    capture: CaptureId,
    digest: ImageHash,
    payload: &str,
) -> Result<OcrPage, StorageError> {
    let document: Document =
        serde_json::from_str(payload).map_err(|_| StorageError::InvalidCache)?;
    let geometry = ManualPanels::new(document.shop, document.location, document.header_bottom)
        .source_geometry(document.dimensions)
        .map_err(|_| StorageError::InvalidCache)?;
    let cards = document
        .cards
        .into_iter()
        .map(|card| ocr_cards::decode(card, geometry.shop_dimensions()))
        .collect::<Result<Vec<_>, _>>()?;
    if !cards.array_windows().all(|[a, b]| a.index < b.index) {
        return Err(StorageError::InvalidCache);
    }
    Ok(OcrPage {
        image: assignment::restore(capture, document.image)?,
        version: document.version.decode()?,
        digest,
        geometry,
        cards,
    })
}
