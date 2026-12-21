// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparison of a row's included container sizes with its prior set.

use crate::assessment::{Deviation, ReferenceAge};
use tallyline_reference_data::api::model::{
    EffectiveStaleness, PriorReference, PriorReferenceSource,
};
use tallyline_shared_kernel::api::model::{ContainerSize, RowId, Timestamp};

/// A size-set comparison independent of reading confidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoDeviation<'a, Id = RowId> {
    row: Id,
    prior: Option<PriorReference<'a>>,
    deviation: Deviation,
    age: ReferenceAge,
}

impl<'a, Id: Copy> CargoDeviation<'a, Id> {
    pub(crate) fn assess(
        row: Id,
        sizes: &[ContainerSize],
        prior: Option<PriorReference<'a>>,
        now: Timestamp,
        staleness: EffectiveStaleness,
    ) -> Self {
        let deviation = match prior {
            None => Deviation::NoReference,
            Some(prior) => {
                let reference = &prior.values().container_sizes;
                if ContainerSize::ALL
                    .iter()
                    .all(|size| sizes.contains(size) == reference.contains(size))
                {
                    Deviation::Equal
                } else {
                    Deviation::Minor
                }
            }
        };
        let age = ReferenceAge::new(prior.map(PriorReference::modified_at), now, staleness);
        Self {
            row,
            prior,
            deviation,
            age,
        }
    }

    /// Returns the stable identity of the assessed row.
    #[must_use]
    pub const fn row(self) -> Id {
        self.row
    }

    /// Returns the prior list in its original order when a comparison was possible.
    #[must_use]
    pub fn reference(self) -> Option<&'a [ContainerSize]> {
        self.prior
            .map(|prior| prior.values().container_sizes.as_slice())
    }

    /// Identifies the source of the size set independently of the other fields.
    #[must_use]
    pub fn reference_source(self) -> Option<PriorReferenceSource> {
        self.prior.map(PriorReference::source)
    }

    /// Returns the original comparison level regardless of the reference age.
    #[must_use]
    pub const fn deviation(self) -> Deviation {
        self.deviation
    }

    /// Returns the reference age, absent for missing or future observations.
    #[must_use]
    pub const fn reference_age_millis(self) -> Option<u128> {
        self.age.millis
    }

    /// Reports whether the prior set exceeds the staleness limit.
    #[must_use]
    pub const fn reference_outdated(self) -> bool {
        self.age.outdated
    }

    /// Returns the display level under the stale-reference rule.
    #[must_use]
    pub fn display_deviation(self) -> Deviation {
        self.age.display(self.deviation)
    }
}
