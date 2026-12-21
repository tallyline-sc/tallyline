// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Frozen schema-nineteen migration SQL and read-only admission guard.

use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use tallyline_adapter_storage::api::StorageError;

const SCHEMA_VERSION: u32 = 19;

pub(super) fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE submission_draft_copies(
            source_job INTEGER PRIMARY KEY REFERENCES submission_jobs(id),
            draft_report INTEGER NOT NULL UNIQUE REFERENCES reports(id),
            source_revision INTEGER NOT NULL CHECK(source_revision>0),
            binding TEXT NOT NULL CHECK(typeof(binding)='text' AND length(binding)=64)
        );
        CREATE INDEX submission_partial_copies ON submission_jobs(id)
            WHERE phase='partially_accepted';
        PRAGMA user_version=19;",
    )?;
    transaction.commit()
}

pub(super) fn open(path: impl AsRef<Path>) -> Result<(), StorageError> {
    let path = path.as_ref();
    if path.try_exists().map_err(StorageError::Filesystem)? {
        let readonly = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        let found: u32 = readonly.pragma_query_one(None, "user_version")?;
        if found > SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchema {
                found,
                supported: SCHEMA_VERSION,
            });
        }
    }
    Ok(())
}
