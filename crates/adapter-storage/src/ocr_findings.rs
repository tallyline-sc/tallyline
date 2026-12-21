// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stored coverage, name uncertainty and catalogue hints for a local OCR Draft.

use crate::api::StorageError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId};
use tallyline_workflows::api::model::{
    CatalogueComparison, NameUncertainty, OcrFindings, ScrollCoverage, ScrollGap, UnlistedCommodity,
};

/// Review findings without original text or authority to mark a row missing.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Findings {
    scroll: Track,
    full_coverage: bool,
    #[serde(with = "Names")]
    names: NameUncertainty,
    partial_only: Vec<u32>,
    repeated_cards: Vec<u32>,
    catalogue: Catalogue,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "NameUncertainty", deny_unknown_fields)]
struct Names {
    clipped: bool,
    unbounded: bool,
    ambiguous: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Track {
    Complete,
    Gaps(Vec<Gap>),
    Unknown,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Gap {
    Before([u8; 32]),
    Between { left: [u8; 32], right: [u8; 32] },
    After([u8; 32]),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Catalogue {
    NoReference,
    SideConflict,
    EmptySide {
        unlisted: Vec<Unlisted>,
    },
    LimitExceeded,
    Compared {
        unobserved: Vec<u32>,
        unlisted: Vec<Unlisted>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Unlisted {
    UnexpectedCommodity(u32),
    InconsistentSide(u32),
    UnverifiedSide(u32),
}

/// Preserves findings in their original geometric and catalogue order.
#[must_use]
pub(crate) fn encode(value: &OcrFindings) -> Findings {
    Findings {
        scroll: match &value.scroll {
            ScrollCoverage::Complete => Track::Complete,
            ScrollCoverage::Unknown => Track::Unknown,
            ScrollCoverage::Gaps(gaps) => {
                Track::Gaps(gaps.iter().copied().map(Gap::from).collect())
            }
        },
        full_coverage: value.full_coverage,
        names: value.names,
        partial_only: value.partial_only.iter().map(|id| id.0).collect(),
        repeated_cards: value.repeated_cards.iter().map(|id| id.0).collect(),
        catalogue: Catalogue::from(&value.catalogue),
    }
}

impl From<ScrollGap> for Gap {
    fn from(value: ScrollGap) -> Self {
        match value {
            ScrollGap::Before(id) => Self::Before(*id.as_sha256()),
            ScrollGap::Between(left, right) => Self::Between {
                left: *left.as_sha256(),
                right: *right.as_sha256(),
            },
            ScrollGap::After(id) => Self::After(*id.as_sha256()),
        }
    }
}

impl From<&CatalogueComparison> for Catalogue {
    fn from(value: &CatalogueComparison) -> Self {
        match value {
            CatalogueComparison::NoReference => Self::NoReference,
            CatalogueComparison::SideConflict => Self::SideConflict,
            CatalogueComparison::EmptySide { unlisted } => Self::EmptySide {
                unlisted: unlisted.iter().copied().map(Unlisted::from).collect(),
            },
            CatalogueComparison::LimitExceeded => Self::LimitExceeded,
            CatalogueComparison::Compared {
                unobserved,
                unlisted,
            } => Self::Compared {
                unobserved: unobserved.iter().map(|id| id.0).collect(),
                unlisted: unlisted.iter().copied().map(Unlisted::from).collect(),
            },
        }
    }
}

impl From<UnlistedCommodity> for Unlisted {
    fn from(value: UnlistedCommodity) -> Self {
        match value {
            UnlistedCommodity::UnexpectedCommodity(id) => Self::UnexpectedCommodity(id.0),
            UnlistedCommodity::InconsistentSide(id) => Self::InconsistentSide(id.0),
            UnlistedCommodity::UnverifiedSide(id) => Self::UnverifiedSide(id.0),
        }
    }
}

/// Checks the stored hints against the contributing pages in scroll order.
///
/// # Errors
/// Refuses inconsistent coverage, repeated cards or contradictory catalogue evidence.
pub(crate) fn decode(value: Findings, pages: &[CaptureId]) -> Result<OcrFindings, StorageError> {
    let scroll = restore_scroll(value.scroll, pages)?;
    let catalogue = restore_catalogue(value.catalogue);
    let partial_only: Vec<_> = value.partial_only.into_iter().map(CommodityId).collect();
    if !value.repeated_cards.is_empty()
        || !ordered(partial_only.iter().copied())
        || (value.full_coverage
            && (scroll != ScrollCoverage::Complete
                || catalogue == CatalogueComparison::SideConflict))
        || !valid_catalogue(&catalogue, &partial_only, value.names)
    {
        return Err(StorageError::InvalidCache);
    }
    Ok(OcrFindings {
        scroll,
        full_coverage: value.full_coverage,
        names: value.names,
        partial_only,
        repeated_cards: Vec::new(),
        catalogue,
    })
}

fn restore_scroll(track: Track, pages: &[CaptureId]) -> Result<ScrollCoverage, StorageError> {
    let order: HashMap<_, _> = pages.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    if pages.is_empty() || order.len() != pages.len() {
        return Err(StorageError::InvalidCache);
    }
    let gaps = match track {
        Track::Unknown => return Ok(ScrollCoverage::Unknown),
        Track::Complete => return Ok(ScrollCoverage::Complete),
        Track::Gaps(gaps) => gaps,
    };
    if gaps.is_empty() || gaps.len() > pages.len() + 1 {
        return Err(StorageError::InvalidCache);
    }
    let mut result = Vec::with_capacity(gaps.len());
    let last = gaps.len() - 1;
    let mut edge = 0;
    for (index, gap) in gaps.into_iter().enumerate() {
        let next = gap.restore();
        edge = advance(next, &order, edge, index, last)?;
        result.push(next);
    }
    Ok(ScrollCoverage::Gaps(result))
}

impl Gap {
    fn restore(self) -> ScrollGap {
        match self {
            Self::Before(id) => ScrollGap::Before(CaptureId::from_sha256(id)),
            Self::Between { left, right } => {
                ScrollGap::Between(CaptureId::from_sha256(left), CaptureId::from_sha256(right))
            }
            Self::After(id) => ScrollGap::After(CaptureId::from_sha256(id)),
        }
    }
}

/// Checks gap order against the furthest covered edge, which can precede a nested page.
fn advance(
    gap: ScrollGap,
    order: &HashMap<CaptureId, usize>,
    edge: usize,
    index: usize,
    last: usize,
) -> Result<usize, StorageError> {
    let position = |id: CaptureId| order.get(&id).copied().ok_or(StorageError::InvalidCache);
    match gap {
        ScrollGap::Before(id) if index == 0 && position(id)? == 0 => Ok(edge),
        ScrollGap::Between(left, right) => {
            let end = position(right)?;
            if !(edge..end).contains(&position(left)?) {
                return Err(StorageError::InvalidCache);
            }
            Ok(end)
        }
        ScrollGap::After(id) if index == last && position(id)? >= edge => Ok(edge),
        ScrollGap::Before(_) | ScrollGap::After(_) => Err(StorageError::InvalidCache),
    }
}

fn restore_catalogue(value: Catalogue) -> CatalogueComparison {
    match value {
        Catalogue::NoReference => CatalogueComparison::NoReference,
        Catalogue::SideConflict => CatalogueComparison::SideConflict,
        Catalogue::EmptySide { unlisted } => CatalogueComparison::EmptySide {
            unlisted: unlisted.into_iter().map(UnlistedCommodity::from).collect(),
        },
        Catalogue::LimitExceeded => CatalogueComparison::LimitExceeded,
        Catalogue::Compared {
            unobserved,
            unlisted,
        } => CatalogueComparison::Compared {
            unobserved: unobserved.into_iter().map(CommodityId).collect(),
            unlisted: unlisted.into_iter().map(UnlistedCommodity::from).collect(),
        },
    }
}

impl From<Unlisted> for UnlistedCommodity {
    fn from(value: Unlisted) -> Self {
        match value {
            Unlisted::UnexpectedCommodity(id) => Self::UnexpectedCommodity(CommodityId(id)),
            Unlisted::InconsistentSide(id) => Self::InconsistentSide(CommodityId(id)),
            Unlisted::UnverifiedSide(id) => Self::UnverifiedSide(CommodityId(id)),
        }
    }
}

fn ordered(ids: impl Iterator<Item = CommodityId>) -> bool {
    let mut previous = 0;
    for id in ids {
        if id.0 <= previous {
            return false;
        }
        previous = id.0;
    }
    true
}

fn valid_catalogue(
    value: &CatalogueComparison,
    partial: &[CommodityId],
    names: NameUncertainty,
) -> bool {
    let (unobserved, unlisted): (&[CommodityId], &[UnlistedCommodity]) = match value {
        CatalogueComparison::NoReference
        | CatalogueComparison::SideConflict
        | CatalogueComparison::LimitExceeded => return true,
        CatalogueComparison::EmptySide { unlisted } => (&[], unlisted),
        CatalogueComparison::Compared {
            unobserved,
            unlisted,
        } => (unobserved, unlisted),
    };
    (!names.unbounded || unobserved.is_empty())
        && ordered(unobserved.iter().copied())
        && ordered(unlisted.iter().map(|item| item.commodity()))
        && unobserved
            .iter()
            .all(|id| partial.binary_search(id).is_err())
        && unlisted.iter().all(|item| {
            let id = item.commodity();
            partial.binary_search(&id).is_err() && unobserved.binary_search(&id).is_err()
        })
}
