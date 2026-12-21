// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Status deviations and the shared presentation rule for stale references.

use std::num::NonZeroU8;
use tallyline_reference_data::api::model::EffectiveStaleness;
use tallyline_shared_kernel::api::model::{RowId, Timestamp};

/// A field's unlowered difference from its reference value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deviation {
    /// The value equals its reference.
    Equal,
    /// The value differs within the effective tolerance.
    Minor,
    /// The value differs beyond the effective tolerance.
    Major,
    /// No comparable reference exists.
    NoReference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceAge {
    pub(crate) millis: Option<u128>,
    pub(crate) outdated: bool,
}

impl ReferenceAge {
    pub(crate) fn new(
        observed: Option<Timestamp>,
        now: Timestamp,
        staleness: EffectiveStaleness,
    ) -> Self {
        let millis = observed.and_then(|time| now.millis().checked_sub(time.millis()));
        let outdated = millis.is_some_and(|age| staleness.exceeded_by_millis(age));
        Self { millis, outdated }
    }

    pub(crate) fn display(self, level: Deviation) -> Deviation {
        if self.outdated && level == Deviation::Minor {
            Deviation::Equal
        } else {
            level
        }
    }
}

/// Assessment of one explicitly entered inventory status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusAssessment<Id = RowId> {
    row: Id,
    value: NonZeroU8,
    reference: Option<NonZeroU8>,
    deviation: Deviation,
    age: ReferenceAge,
}
impl<Id: Copy> StatusAssessment<Id> {
    pub(crate) fn assess(
        row: Id,
        value: NonZeroU8,
        reference: Option<NonZeroU8>,
        age: ReferenceAge,
    ) -> Self {
        let deviation = match reference.map(|prior| value.get().abs_diff(prior.get())) {
            None => Deviation::NoReference,
            Some(0) => Deviation::Equal,
            Some(1) => Deviation::Minor,
            Some(_) => Deviation::Major,
        };
        Self {
            row,
            value,
            reference,
            deviation,
            age,
        }
    }
    /// Returns the stable assessed row identity.
    #[must_use]
    pub const fn row(self) -> Id {
        self.row
    }
    /// Returns the explicit code being compared.
    #[must_use]
    pub const fn value(self) -> NonZeroU8 {
        self.value
    }
    /// Returns the comparable terminal status, absent when unknown.
    #[must_use]
    pub const fn reference(self) -> Option<NonZeroU8> {
        self.reference
    }
    /// Returns the unlowered deviation used by the release gate.
    #[must_use]
    pub const fn deviation(self) -> Deviation {
        self.deviation
    }
    /// Returns the prior age in milliseconds, absent when no comparable reference or age exists.
    #[must_use]
    pub const fn reference_age_millis(self) -> Option<u128> {
        self.age.millis
    }
    /// Reports whether the comparable reference exceeds the effective staleness limit.
    #[must_use]
    pub const fn reference_outdated(self) -> bool {
        self.age.outdated
    }
    /// Returns presentation severity without weakening the unlowered deviation.
    #[must_use]
    pub fn display_deviation(self) -> Deviation {
        self.age.display(self.deviation)
    }
}

impl Deviation {
    /// Reports whether this unlowered level invalidates approval at the previous level.
    #[must_use]
    pub const fn is_worse_than(self, previous: Self) -> bool {
        matches!(
            (previous, self),
            (Self::Equal | Self::NoReference, Self::Minor | Self::Major)
                | (Self::Minor, Self::Major)
        )
    }
}
