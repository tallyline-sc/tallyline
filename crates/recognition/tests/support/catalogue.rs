// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared, in-memory reference snapshots for supplied reading tests.

use std::convert::Infallible;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, ReferenceSnapshot, UexEnvironment,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;

pub(super) const NOW: Timestamp = Timestamp::from_seconds(2_000_000);

struct Time;

impl Clock for Time {
    fn now(&self) -> Timestamp {
        NOW
    }
}

struct Catalogue(Vec<CachedReference>);

impl ReferenceDataCache for Catalogue {
    type Error = Infallible;

    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        Ok(self.0.clone())
    }

    fn replace(&mut self, entry: &CachedReference) -> Result<(), Self::Error> {
        self.0
            .retain(|cached| cached.endpoint() != entry.endpoint());
        self.0.push(entry.clone());
        Ok(())
    }
}

pub(super) fn cached(
    environment: UexEnvironment,
    data: impl IntoIterator<Item = EndpointData>,
) -> ReferenceSnapshot {
    let entries = data
        .into_iter()
        .map(|data| CachedReference::new(NOW, data))
        .collect();
    let Ok(application) = ReferenceApplication::load(Catalogue(entries), Time);
    application.snapshot(environment)
}
