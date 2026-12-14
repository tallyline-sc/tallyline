// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Successful version refreshes at the Reference Data and Game Environment boundary.

use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::ObservationError;
use tallyline_reference_data::api::model::{Endpoint, ReferenceDataRefreshed};

/// Records the pair from a successful game-versions fetch and ignores other refreshes.
///
/// # Errors
/// Returns an observation error without changing the history if the event is inconsistent.
pub fn observe_game_versions(
    history: &mut GameVersionHistory,
    event: &ReferenceDataRefreshed,
) -> Result<(), ObservationError> {
    match (
        event.endpoint == Endpoint::GameVersions,
        &event.game_versions,
    ) {
        (true, Some(versions)) => {
            history.observe(event.fetched_at, &versions.live, versions.ptu.as_deref())
        }
        (false, None) => Ok(()),
        (true, None) | (false, Some(_)) => Err(ObservationError::InconsistentRefresh),
    }
}
