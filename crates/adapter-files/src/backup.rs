// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic migration backup sets and recognised-set retention.

use crate::file_metadata::{self, linked, regular_file};
use crate::layout::StorageLayout;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tallyline_shared_kernel::api::{Clock, model::Timestamp};

const MANIFEST: &str = "manifest.json";
const CONFIG: &str = "settings.json";
const DATABASE: &str = "tallyline.db";
const RETAINED_SETS: usize = 3;
const MAX_MANIFEST_BYTES: u64 = 16 * 1024;
const MAX_PREVIEW_CONFIG_BYTES: u64 = 4 * 1024 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    #[serde(default)]
    sequence: Option<u64>,
    taken_at_ms: u64,
    config_schema: Option<u32>,
    database_schema: Option<u32>,
    config_file: Option<String>,
    database_file: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct BackupOrder {
    sequence: Option<u64>,
    taken_at_ms: u64,
}

impl Manifest {
    fn order(&self) -> BackupOrder {
        BackupOrder {
            sequence: self.sequence,
            taken_at_ms: self.taken_at_ms,
        }
    }

    fn config_matches(&self, directory: &Path) -> bool {
        let Some(expected) = self.config_schema else {
            return true;
        };
        let Ok(raw) = file_metadata::read_text(&directory.join(CONFIG), MAX_PREVIEW_CONFIG_BYTES)
        else {
            return false;
        };
        let Ok(document) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return false;
        };
        crate::config::schema_version(&document).is_ok_and(|actual| actual == u64::from(expected))
    }
}

/// Expected identity of a database in a completed local backup set.
pub struct BackupCandidate {
    /// Time shared by the snapshot and manifest.
    pub taken_at: Timestamp,
    /// SQLite user version in the manifest.
    pub database_schema: u32,
    /// Supported settings schema, absent for a database-only set.
    pub config_schema: Option<u32>,
}

/// Commits exact config bytes and an optional coordinated database backup as one set.
/// Callers must serialise writes under the application single-writer lease.
pub struct BackupSetStore {
    directory: PathBuf,
}

impl BackupSetStore {
    /// Selects the documented durable backup directory.
    #[must_use]
    pub const fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// Backs up config only after confirming that no application database exists.
    ///
    /// # Errors
    /// Refuses an existing database, unreadable location, clock overflow or failed backup.
    pub fn backup_without_database(
        &self,
        layout: &StorageLayout,
        schema: u32,
        bytes: &[u8],
        clock: &impl Clock,
    ) -> io::Result<PathBuf> {
        match fs::symlink_metadata(layout.data().join(DATABASE)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
            Ok(_) => {
                return Err(io::Error::other(
                    "database migration requires a coordinated SQLite backup",
                ));
            }
        }
        self.write(Some((schema, bytes)), clock, |_, _| Ok(None))
    }

    /// Writes a complete set before retaining the three latest completed creations.
    /// A persisted sequence preserves creation order across clock rollback and restart.
    /// The callback must create the supplied database file through SQLite and return its schema.
    ///
    /// # Errors
    /// Returns clock, sequence-exhaustion, collision, filesystem, callback or manifest errors.
    /// No prior set is pruned before the new set is complete and validated.
    pub fn write(
        &self,
        config: Option<(u32, &[u8])>,
        clock: &impl Clock,
        database: impl FnOnce(&Path, Timestamp) -> io::Result<Option<u32>>,
    ) -> io::Result<PathBuf> {
        let taken_at = clock.now();
        let taken_at_ms = u64::try_from(taken_at.millis()).map_err(io::Error::other)?;
        fs::create_dir_all(&self.directory)?;
        let name = format!(
            "{taken_at_ms}-v{}",
            config.map_or_else(|| "none".to_owned(), |(schema, _)| schema.to_string())
        );
        let pending = self.directory.join(format!("{name}.pending"));
        let complete = self.directory.join(name);
        if complete.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "backup timestamp already exists",
            ));
        }
        let sequence = self
            .completed_sets(Scan::Retention)?
            .into_iter()
            .filter_map(|(manifest, _)| manifest.sequence)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "backup creation sequence is exhausted",
                )
            })?;
        fs::create_dir(&pending)?;
        let result = (|| {
            let database_schema = database(&pending.join(DATABASE), taken_at)?;
            if database_schema.is_some() != pending.join(DATABASE).is_file() {
                return Err(io::Error::other(
                    "database backup callback returned an inconsistent set",
                ));
            }
            if let Some((_, bytes)) = config {
                write_synced(&pending.join(CONFIG), bytes)?;
            }
            let manifest = Manifest {
                schema_version: 1,
                sequence: Some(sequence),
                taken_at_ms,
                config_schema: config.map(|(schema, _)| schema),
                database_schema,
                config_file: config.map(|_| CONFIG.to_owned()),
                database_file: database_schema.map(|_| DATABASE.to_owned()),
            };
            write_synced(
                &pending.join(MANIFEST),
                &serde_json::to_vec_pretty(&manifest)?,
            )?;
            fs::rename(&pending, &complete)
        })();
        if let Err(error) = result {
            fs::remove_dir_all(&pending)?;
            return Err(error);
        }
        self.prune(&complete)?;
        Ok(complete)
    }

    /// Returns the newest matching database time in creation order, without pruning.
    ///
    /// The caller checks the snapshot against the manifest under the single-writer lease.
    ///
    /// # Errors
    /// Returns an inaccessible backup directory. Unreadable candidates cannot qualify.
    pub fn latest_database(
        &self,
        mut matches: impl FnMut(&Path, BackupCandidate) -> bool,
    ) -> io::Result<Option<Timestamp>> {
        match fs::symlink_metadata(&self.directory) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
            Ok(metadata) if linked(&metadata) => return Ok(None),
            Ok(_) => {}
        }
        let mut sets = self.completed_sets(Scan::Preview)?;
        sets.sort_by_key(|(manifest, _)| manifest.order());
        for (manifest, directory) in sets.into_iter().rev() {
            let Some(database_schema) = manifest.database_schema else {
                continue;
            };
            let taken_at = Timestamp::from_millis(manifest.taken_at_ms);
            let candidate = BackupCandidate {
                taken_at,
                database_schema,
                config_schema: manifest.config_schema,
            };
            if manifest.config_matches(&directory) && matches(&directory.join(DATABASE), candidate)
            {
                return Ok(Some(taken_at));
            }
        }
        Ok(None)
    }

    fn completed_sets(&self, scan: Scan) -> io::Result<Vec<(Manifest, PathBuf)>> {
        let mut sets = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            match recognised_set(&entry.path()) {
                Ok(Some(manifest)) => sets.push((manifest, entry.path())),
                Ok(None) => {}
                Err(_) if matches!(scan, Scan::Preview) => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(sets)
    }

    fn prune(&self, current: &Path) -> io::Result<()> {
        let mut sets = self.completed_sets(Scan::Retention)?;
        if !sets.iter().any(|(_, path)| path == current) {
            return Err(io::Error::other(
                "completed backup set could not be validated",
            ));
        }
        let excess = sets.len().saturating_sub(RETAINED_SETS);
        sets.retain(|(_, path)| path != current);
        sets.sort_by(|(left, a), (right, b)| (left.order(), a).cmp(&(right.order(), b)));
        for (_, directory) in sets.into_iter().take(excess) {
            fs::remove_dir_all(directory)?;
        }
        Ok(())
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

enum Scan {
    Preview,
    Retention,
}

fn recognised_set(path: &Path) -> io::Result<Option<Manifest>> {
    let directory = fs::symlink_metadata(path)?;
    if !directory.is_dir() || linked(&directory) {
        return Ok(None);
    }
    let file = path.join(MANIFEST);
    let metadata = match fs::symlink_metadata(&file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !regular_file(&metadata) || metadata.len() > MAX_MANIFEST_BYTES {
        return Ok(None);
    }
    let bytes = fs::read(file)?;
    let Ok(manifest) = serde_json::from_slice::<Manifest>(&bytes) else {
        return Ok(None);
    };
    if manifest.schema_version != 1
        || manifest.sequence == Some(0)
        || manifest.config_file.as_deref() != manifest.config_schema.map(|_| CONFIG)
        || manifest.database_file.as_deref() != manifest.database_schema.map(|_| DATABASE)
    {
        return Ok(None);
    }
    let expected = format!(
        "{}-v{}",
        manifest.taken_at_ms,
        manifest
            .config_schema
            .map_or_else(|| "none".to_owned(), |schema| schema.to_string())
    );
    if path.file_name().and_then(|name| name.to_str()) != Some(&expected) {
        return Ok(None);
    }
    let expected_count = 1
        + usize::from(manifest.config_schema.is_some())
        + usize::from(manifest.database_schema.is_some());
    let entries = fs::read_dir(path)?
        .take(expected_count + 1)
        .collect::<io::Result<Vec<_>>>()?;
    if entries.len() != expected_count {
        return Ok(None);
    }
    for entry in entries {
        if !regular_file(&entry.metadata()?)
            || ![
                Some(MANIFEST),
                manifest.config_file.as_deref(),
                manifest.database_file.as_deref(),
            ]
            .contains(&entry.file_name().to_str())
        {
            return Ok(None);
        }
    }
    Ok(Some(manifest))
}
