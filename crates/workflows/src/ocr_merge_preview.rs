// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Revision-bound comparison of working values before an explicit merge.

use crate::api::model::{GroupVersion, OcrDraft, OcrDraftError};
use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU8;
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, PricePerScu, ReportId, ScuQuantity, Timestamp,
};

/// Different working values, including a choice made in only one draft.
#[derive(Debug, PartialEq, Eq)]
pub enum OcrDifference {
    /// Unit price in aUEC per SCU.
    Price {
        /// UEX commodity.
        commodity: CommodityId,
        /// Working value on the open draft.
        current: Option<PricePerScu>,
        /// Working value on the other draft.
        other: Option<PricePerScu>,
    },
    /// Stock in SCU, including explicit zero.
    Stock {
        /// UEX commodity.
        commodity: CommodityId,
        /// Working value on the open draft.
        current: Option<ScuQuantity>,
        /// Working value on the other draft.
        other: Option<ScuQuantity>,
    },
    /// Side-specific inventory code.
    Status {
        /// UEX commodity.
        commodity: CommodityId,
        /// Working value on the open draft.
        current: Option<NonZeroU8>,
        /// Working value on the other draft.
        other: Option<NonZeroU8>,
    },
    /// Selected set of container sizes.
    Sizes {
        /// UEX commodity.
        commodity: CommodityId,
        /// Working value on the open draft.
        current: Option<Vec<ContainerSize>>,
        /// Working value on the other draft.
        other: Option<Vec<ContainerSize>>,
    },
}

impl OcrDifference {
    /// Returns the commodity whose working field differs.
    #[must_use]
    pub const fn commodity(&self) -> CommodityId {
        match self {
            Self::Price { commodity, .. }
            | Self::Stock { commodity, .. }
            | Self::Status { commodity, .. }
            | Self::Sizes { commodity, .. } => *commodity,
        }
    }
}

/// Source of a field in a comparison of two sets of pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OcrSide {
    /// The saved destination.
    Current,
    /// The other draft or incoming queue pages.
    Other,
}

/// A revision-bound comparison without permission to replace either source.
#[derive(Debug, PartialEq, Eq)]
pub struct OcrMergePreview<I = ReportId> {
    current: ReportId,
    binding: [u8; 32],
    other: I,
    other_binding: [u8; 32],
    pages: usize,
    earliest: Timestamp,
    differences: Vec<OcrDifference>,
    check_version: bool,
    unique: BTreeMap<CommodityId, OcrSide>,
}

impl OcrMergePreview {
    /// Compares the displayed report with a second checked draft in the same read transaction.
    ///
    /// # Errors
    /// Refuses a stale inspection, incompatible assignments or inconsistent size choices.
    pub fn compare(
        shown: &OcrDraft,
        current: &OcrDraft,
        other: &OcrDraft,
    ) -> Result<Self, OcrDraftError> {
        if !current.matches_view(shown) {
            return Err(OcrDraftError::Conflict);
        }
        if current.id == other.id {
            return Err(OcrDraftError::Grouping);
        }
        Self::from_sources(current, other)
    }

    /// Returns the sole report containing this commodity.
    #[must_use]
    pub fn only_row(&self, field: &OcrDifference) -> Option<ReportId> {
        self.only_side(field).map(|side| match side {
            OcrSide::Current => self.current,
            OcrSide::Other => self.other,
        })
    }
}

impl<I: Copy + Eq> OcrMergePreview<I> {
    pub(crate) fn from_sources(
        current: &OcrDraft,
        other: &OcrDraft<I>,
    ) -> Result<Self, OcrDraftError> {
        let target = current
            .reference_environment()
            .ok_or(OcrDraftError::Invalid)?;
        if current.key != other.key || other.reference_environment() != Some(target) {
            return Err(OcrDraftError::Grouping);
        }
        let mut seen = HashSet::new();
        if current
            .pages
            .iter()
            .chain(&other.pages)
            .any(|page| !seen.insert(page.image.origin().id))
        {
            return Err(OcrDraftError::Grouping);
        }
        let mut differences = Vec::new();
        let mut unique = BTreeMap::new();
        let additional = other
            .choices
            .keys()
            .filter(|id| !current.choices.contains_key(id));
        for &commodity in current.choices.keys().chain(additional) {
            let left = current.choices.get(&commodity);
            let right = other.choices.get(&commodity);
            if left.is_none() {
                unique.insert(commodity, OcrSide::Other);
            } else if right.is_none() {
                unique.insert(commodity, OcrSide::Current);
            }
            let first = left.and_then(|row| row.price).map(|field| field.value);
            let second = right.and_then(|row| row.price).map(|field| field.value);
            if first != second {
                differences.push(OcrDifference::Price {
                    commodity,
                    current: first,
                    other: second,
                });
            }
            let first = left.and_then(|row| row.stock).map(|field| field.value);
            let second = right.and_then(|row| row.stock).map(|field| field.value);
            if first != second {
                differences.push(OcrDifference::Stock {
                    commodity,
                    current: first,
                    other: second,
                });
            }
            let first = left.and_then(|row| row.status);
            let second = right.and_then(|row| row.status);
            if first != second {
                differences.push(OcrDifference::Status {
                    commodity,
                    current: first,
                    other: second,
                });
            }
            let first = sizes(current, commodity)?;
            let second = sizes(other, commodity)?;
            if first != second {
                differences.push(OcrDifference::Sizes {
                    commodity,
                    current: first.map(<[_]>::to_vec),
                    other: second.map(<[_]>::to_vec),
                });
            }
        }
        Ok(Self {
            current: current.id,
            binding: current.review.binding,
            other: other.id,
            other_binding: other.review.binding,
            earliest: current.observation_time().min(other.observation_time()),
            pages: current.pages.len() + other.pages.len(),
            differences,
            unique,
            check_version: !matches!((current.saved_version(), other.saved_version()),
                (GroupVersion::Certain(a), GroupVersion::Certain(b)) if a == b),
        })
    }

    /// Checks the selected pair against the revision still on screen.
    #[must_use]
    pub fn matches(&self, draft: &OcrDraft, other: I) -> bool {
        self.current == draft.id && self.binding == draft.review.binding && self.other == other
    }

    pub(crate) fn matches_other(&self, draft: &OcrDraft<I>) -> bool {
        self.other == draft.id && self.other_binding == draft.review.binding
    }

    /// Returns the sole source of a commodity absent from the other set of pages.
    #[must_use]
    pub fn only_side(&self, field: &OcrDifference) -> Option<OcrSide> {
        self.unique.get(&field.commodity()).copied()
    }

    /// Returns the open draft number.
    #[must_use]
    pub const fn current(&self) -> ReportId {
        self.current
    }

    /// Returns whether any page or correction lacks the same certain patch.
    #[must_use]
    pub const fn needs_version_review(&self) -> bool {
        self.check_version
    }

    /// Identifies the second set of pages.
    #[must_use]
    pub const fn other(&self) -> I {
        self.other
    }

    /// Returns the total number of source pages.
    #[must_use]
    pub const fn pages(&self) -> usize {
        self.pages
    }

    /// Returns the earlier effective time, including manual corrections.
    #[must_use]
    pub const fn earliest(&self) -> Timestamp {
        self.earliest
    }

    /// Returns differing fields without selecting a winner.
    #[must_use]
    pub fn differences(&self) -> &[OcrDifference] {
        &self.differences
    }
}

fn sizes<I>(
    draft: &OcrDraft<I>,
    id: CommodityId,
) -> Result<Option<&[ContainerSize]>, OcrDraftError> {
    let Some(_) = draft.choices.get(&id).and_then(|row| row.sizes) else {
        return Ok(None);
    };
    draft
        .selected_sizes(id)
        .map(Some)
        .ok_or(OcrDraftError::Invalid)
}
