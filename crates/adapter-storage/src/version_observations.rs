// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Successful version observations shared by the capture and reference workers.

use crate::api::StorageError;
use crate::reference_cache::SqliteReferenceCache;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::io;
use tallyline_reference_data::api::model::{
    CachedReference, Endpoint, EndpointData, GameVersions, ReferenceDataRefreshed,
};
use tallyline_shared_kernel::api::model::Timestamp;

pub(crate) fn record(
    transaction: &Transaction<'_>,
    entry: &CachedReference,
) -> Result<(), StorageError> {
    let EndpointData::GameVersions(pair) = entry.data() else {
        return Ok(());
    };
    let at = i64::try_from(entry.fetched_at().millis()).map_err(|_| StorageError::InvalidCache)?;
    let previous = transaction
        .query_row(
            "SELECT first_ms,last_ms,live=?1 AND ptu IS ?2 FROM version_observations
         ORDER BY first_ms DESC LIMIT 1",
            params![pair.live, pair.ptu],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()?;
    if let Some((first, last, same)) = previous {
        if at < last || (at == last && !same) {
            return Err(StorageError::InvalidCache);
        }
        if same {
            transaction.execute(
                "UPDATE version_observations SET last_ms=?2 WHERE first_ms=?1",
                [first, at],
            )?;
            return Ok(());
        }
    }
    transaction.execute(
        "INSERT INTO version_observations(first_ms,last_ms,live,ptu) VALUES(?1,?1,?2,?3)",
        params![at, pair.live, pair.ptu],
    )?;
    Ok(())
}

impl SqliteReferenceCache {
    /// Replays the endpoints of each uninterrupted pair of observed labels before intake.
    /// A missing PTU label breaks its run even if LIVE stays the same.
    ///
    /// # Errors
    /// Rejects inconsistent intervals and propagates delivery failures.
    pub fn restore_version_observations(
        &self,
        mut deliver: impl FnMut(ReferenceDataRefreshed) -> io::Result<()>,
    ) -> Result<(), StorageError> {
        replay(&self.connection, |event| {
            deliver(event).map_err(StorageError::Filesystem)
        })
    }
}

pub(crate) fn replay(
    connection: &Connection,
    mut deliver: impl FnMut(ReferenceDataRefreshed) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let mut query = connection
        .prepare("SELECT first_ms,last_ms,live,ptu FROM version_observations ORDER BY first_ms")?;
    let mut rows = query.query([])?;
    let mut previous = None;
    while let Some(row) = rows.next()? {
        let millis = |column: usize| {
            u64::try_from(row.get::<_, i64>(column)?).map_err(|_| StorageError::InvalidCache)
        };
        let first = millis(0)?;
        let last = millis(1)?;
        if first > last || previous.is_some_and(|at| first <= at) {
            return Err(StorageError::InvalidCache);
        }
        let mut publish = |at| {
            let event = ReferenceDataRefreshed {
                endpoint: Endpoint::GameVersions,
                fetched_at: Timestamp::from_millis(at),
                game_versions: Some(GameVersions {
                    live: row.get(2)?,
                    ptu: row.get(3)?,
                }),
            };
            deliver(event)
        };
        publish(first)?;
        if last != first {
            publish(last)?;
        }
        previous = Some(last);
    }
    Ok(())
}
