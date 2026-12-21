// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Distinct masked file identities from one unchanged database revision.

use crate::api::StorageError;
use crate::{backup, ocr_read, reference_cache};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;
use tallyline_reporting::api::model::ImageHash;

/// Verifies complete Drafts one at a time under the application writer lease.
///
/// # Errors
/// Returns no partial set on cancellation, uncertain ownership or an unreadable database.
pub fn ocr_panel_owners(
    path: &Path,
    mut cancelled: impl FnMut() -> bool,
) -> Result<HashSet<ImageHash>, StorageError> {
    let mut active = || {
        if cancelled() {
            Err(StorageError::Filesystem(
                std::io::ErrorKind::Interrupted.into(),
            ))
        } else {
            Ok(())
        }
    };
    active()?;
    let mut connection = reference_cache::live_reader(path)?;
    let revision = data_version(&connection)?;
    if backup::unmarked_version(&connection)? != reference_cache::SCHEMA_VERSION {
        return Err(StorageError::InvalidCache);
    }
    let mut owners = HashSet::new();
    for id in ocr_read::ordered_ids(&connection)? {
        active()?;
        let tx = connection.transaction()?;
        let draft = ocr_read::read(&tx, id)?.ok_or(StorageError::InvalidCache)?;
        tx.commit()?;
        owners.extend(draft.pages.into_iter().map(|page| page.digest));
    }
    active()?;
    if data_version(&connection)? != revision {
        return Err(StorageError::Filesystem(
            std::io::ErrorKind::WouldBlock.into(),
        ));
    }
    Ok(owners)
}

// Compare on the same connection so an intervening write invalidates the entire scan.
fn data_version(connection: &Connection) -> Result<i64, StorageError> {
    Ok(connection.pragma_query_one(None, "data_version")?)
}
