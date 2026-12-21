// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Frozen Schema-twenty storage fixture for the capture queue.

use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use tallyline_adapter_storage::api::StorageError;

const SCHEMA_VERSION: u32 = 20;

pub(super) fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE processed_files(
            digest BLOB PRIMARY KEY CHECK(length(digest)=32),
            original_path BLOB NOT NULL CHECK(length(original_path)>1),
            size INTEGER NOT NULL CHECK(size>=0),
            modified_s INTEGER NOT NULL CHECK(modified_s>=0),
            modified_ns INTEGER NOT NULL CHECK(modified_ns BETWEEN 0 AND 999999999),
            observed_ms INTEGER NOT NULL CHECK(observed_ms>=0),
            state TEXT NOT NULL CHECK(state IN ('decoding','interrupted','imported',
                'unreadable','header','memory','hdr','colour','format','size','pixels','profile','decode')),
            attempt BLOB,
            CHECK(CASE WHEN state='decoding' THEN attempt IS NOT NULL AND length(attempt)=16
                ELSE attempt IS NULL END)
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX pending_decodes ON processed_files(state) WHERE state='decoding';
        CREATE TABLE capture_queue(
            position INTEGER PRIMARY KEY CHECK(position>0),
            digest BLOB NOT NULL UNIQUE REFERENCES processed_files(digest),
            payload TEXT NOT NULL CHECK(length(payload) BETWEEN 1 AND 1024)
        ) STRICT;
        CREATE TABLE capture_imports(
            digest BLOB PRIMARY KEY REFERENCES capture_queue(digest) ON DELETE CASCADE
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE version_observations(
            first_ms INTEGER PRIMARY KEY CHECK(first_ms>=0),
            last_ms INTEGER NOT NULL CHECK(last_ms>=first_ms),
            live TEXT NOT NULL,
            ptu TEXT
        ) STRICT, WITHOUT ROWID;
        PRAGMA user_version=20;",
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
