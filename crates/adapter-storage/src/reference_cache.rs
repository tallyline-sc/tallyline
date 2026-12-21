// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic reference cache projection and mapped JSON persistence.

use crate::api::StorageError;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tallyline_reference_data::api::ReferenceDataCache;
use tallyline_reference_data::api::model::{
    CachedReference, Commodity, CommodityAverages, EndpointData, GameVersions, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{CommodityId, PricePerScu, Timestamp, TradeSide};

pub(crate) const SCHEMA_VERSION: u32 = 28;
pub(crate) const SQLITE_BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

const MIGRATION:&str="CREATE TABLE ref_cache(endpoint TEXT PRIMARY KEY, fetched_at TEXT NOT NULL, payload TEXT NOT NULL);
CREATE TABLE ref_commodities(id INTEGER PRIMARY KEY, name TEXT NOT NULL, code TEXT NOT NULL, available_live INTEGER NOT NULL);
CREATE INDEX ref_commodities_name ON ref_commodities(name);
CREATE INDEX ref_commodities_code ON ref_commodities(code);
PRAGMA user_version=1;";

/// Owns the reference cache connection on its dedicated storage worker.
pub struct SqliteReferenceCache {
    pub(crate) connection: Connection,
}

impl SqliteReferenceCache {
    /// Opens the application database and applies forward migrations.
    ///
    /// # Errors
    /// Returns an inaccessible database, unknown schema or failed migration.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::open_with_migration_backup(path, |_, _| Err(StorageError::MigrationBackupRequired))
    }

    /// Reopens the current working schema for a worker after coordinated startup.
    ///
    /// # Errors
    /// Refuses missing files, pending restores, schema mismatches and invalid history.
    pub fn reopen(path: &Path) -> Result<Self, StorageError> {
        Self::check_existing(path)?;
        let connection = existing_writer(path)?;
        if crate::backup::working_version(&connection)? != SCHEMA_VERSION {
            return Err(StorageError::InvalidCache);
        }
        crate::draft_copy::verify_history(&connection)?;
        Ok(Self { connection })
    }

    /// Checks an existing working database without creating or migrating it.
    ///
    /// # Errors
    /// Returns an inaccessible file, unsupported schema or a pending or invalid backup.
    pub fn check_existing(path: &Path) -> Result<(), StorageError> {
        if path.try_exists().map_err(StorageError::Filesystem)? {
            crate::backup::working_version(&read_only(path)?)?;
        }
        Ok(())
    }

    /// Opens a cache, backing up existing old schemas before the forward transaction.
    ///
    /// The application coordinator must commit a verified backup set before returning success.
    ///
    /// # Errors
    /// Returns an unsupported schema, failed backup or rolled-back migration.
    pub fn open_with_migration_backup(
        path: impl AsRef<Path>,
        backup: impl FnOnce(&mut Self, u32) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        let path = path.as_ref();
        Self::check_existing(path)?;
        let connection = writer(path, WRITE_FLAGS | OpenFlags::SQLITE_OPEN_CREATE)?;
        let mut cache = Self { connection };
        let version = crate::backup::working_version(&cache.connection)?;
        if version < SCHEMA_VERSION {
            if version != 0 {
                backup(&mut cache, version)?;
            }
            let transaction = cache.connection.transaction()?;
            apply_migrations(&transaction, version, SCHEMA_VERSION)?;
            if !crate::ocr_read::ownership_valid(&transaction)? {
                return Err(StorageError::InvalidCache);
            }
            crate::draft_copy::verify_history(&transaction)?;
            transaction.commit()?;
        } else {
            crate::draft_copy::verify_history(&cache.connection)?;
        }
        Ok(cache)
    }
}

pub(crate) fn apply_migrations(
    connection: &Connection,
    version: u32,
    target: u32,
) -> Result<(), StorageError> {
    for next in version + 1..=target {
        match next {
            1 => connection.execute_batch(MIGRATION)?,
            2 => crate::migration::schema_two(connection)?,
            3 => crate::migration::schema_three(connection)?,
            4 => crate::migration::schema_four(connection)?,
            5 => crate::migration::schema_five(connection)?,
            6 => crate::migration::schema_six(connection)?,
            7 => crate::migration::schema_seven(connection)?,
            8 => crate::migration::schema_eight(connection)?,
            9 => crate::migration::schema_nine(connection)?,
            10 => crate::migration::schema_ten(connection)?,
            11 => crate::migration::schema_eleven(connection)?,
            12 => crate::migration::schema_twelve(connection)?,
            13 => crate::migration::schema_thirteen(connection)?,
            14 => crate::migration::schema_fourteen(connection)?,
            15 => crate::migration::schema_fifteen(connection)?,
            16 => crate::migration::schema_sixteen(connection)?,
            17 => crate::migration::schema_seventeen(connection)?,
            18 => crate::migration::schema_eighteen(connection)?,
            19 => crate::migration::schema_nineteen(connection)?,
            20 => crate::migration::schema_twenty(connection)?,
            21 => crate::migration::schema_twenty_one(connection)?,
            22 => crate::migration::schema_twenty_two(connection)?,
            23 => crate::migration::schema_twenty_three(connection)?,
            24 => crate::migration::schema_twenty_four(connection)?,
            25 => crate::migration::schema_twenty_five(connection)?,
            26 => crate::migration::schema_twenty_six(connection)?,
            27 => crate::migration::schema_twenty_seven(connection)?,
            28 => crate::migration::schema_twenty_eight(connection)?,
            _ => return Err(StorageError::InvalidCache),
        }
    }
    Ok(())
}

const WRITE_FLAGS: OpenFlags = OpenFlags::SQLITE_OPEN_READ_WRITE
    .union(OpenFlags::SQLITE_OPEN_NO_MUTEX)
    .union(OpenFlags::SQLITE_OPEN_NOFOLLOW);

pub(crate) fn existing_writer(path: &Path) -> Result<Connection, StorageError> {
    writer(path, WRITE_FLAGS)
}

fn writer(path: &Path, flags: OpenFlags) -> Result<Connection, StorageError> {
    let connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
    Ok(connection)
}

const READ_FLAGS: OpenFlags = OpenFlags::SQLITE_OPEN_READ_ONLY
    .union(OpenFlags::SQLITE_OPEN_NO_MUTEX)
    .union(OpenFlags::SQLITE_OPEN_NOFOLLOW);

pub(crate) fn live_reader(path: &Path) -> Result<Connection, StorageError> {
    let connection = Connection::open_with_flags(path, READ_FLAGS)?;
    connection.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
    Ok(connection)
}

pub(crate) fn read_only(path: &Path) -> Result<Connection, StorageError> {
    let flags = READ_FLAGS;
    let connection =
        match crate::snapshot_path::standalone_uri(path).map_err(StorageError::Filesystem)? {
            Some(uri) => Connection::open_with_flags(uri, flags | OpenFlags::SQLITE_OPEN_URI)?,
            None => Connection::open_with_flags(path, flags)?,
        };
    connection.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
    Ok(connection)
}

pub(crate) fn supported_version(connection: &Connection) -> Result<u32, StorageError> {
    let found = connection.pragma_query_one(None, "user_version")?;
    if found > SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchema {
            found,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(found)
}

#[derive(Serialize, Deserialize)]
struct CommodityDocument {
    id: u32,
    name: String,
    code: String,
    available_live: bool,
    #[serde(default)]
    average_buy: Option<String>,
    #[serde(default)]
    average_sell: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct GameVersionsDocument {
    live: String,
    ptu: Option<String>,
}
pub(crate) fn timestamp(fetched_at: &str) -> Result<Timestamp, StorageError> {
    let millis = fetched_at
        .parse::<u128>()
        .map_err(|_| StorageError::InvalidCache)?;
    if let Ok(millis) = u64::try_from(millis) {
        Ok(Timestamp::from_millis(millis))
    } else if millis.is_multiple_of(1_000) {
        Ok(Timestamp::from_seconds(
            u64::try_from(millis / 1_000).map_err(|_| StorageError::InvalidCache)?,
        ))
    } else {
        Err(StorageError::InvalidCache)
    }
}

pub(crate) fn decode(endpoint: &str, payload: &str) -> Result<EndpointData, StorageError> {
    if endpoint.starts_with("terminal_priors:") {
        let priors = crate::prior_document::decode(payload)?;
        if endpoint != format!("terminal_priors:{}", priors.terminal().0) {
            return Err(StorageError::InvalidCache);
        }
        return Ok(EndpointData::TerminalPriors(priors));
    }
    match endpoint {
        "commodities" => {
            let documents: Vec<CommodityDocument> =
                serde_json::from_str(payload).map_err(|_| StorageError::InvalidCache)?;
            Ok(EndpointData::Commodities(
                documents
                    .into_iter()
                    .map(|document| {
                        Ok(Commodity::new(
                            CommodityId(document.id),
                            &document.name,
                            &document.code,
                            document.available_live,
                            CommodityAverages::new(
                                parse_average(document.average_buy)?,
                                parse_average(document.average_sell)?,
                            ),
                        ))
                    })
                    .collect::<Result<Vec<_>, StorageError>>()?,
            ))
        }
        "terminals" => crate::terminal_document::decode(payload).map(EndpointData::Terminals),
        "game_versions" => {
            let document: GameVersionsDocument =
                serde_json::from_str(payload).map_err(|_| StorageError::InvalidCache)?;
            Ok(EndpointData::GameVersions(GameVersions {
                live: document.live,
                ptu: document.ptu,
            }))
        }
        "parameters" => crate::parameter_document::decode(payload).map(EndpointData::Parameters),
        "status_levels" => crate::status_document::decode(payload).map(EndpointData::StatusLevels),
        _ => Err(StorageError::InvalidCache),
    }
}

pub(crate) fn encode(data: &EndpointData) -> Result<(String, String), StorageError> {
    let (endpoint, payload) = match data {
        EndpointData::TerminalPriors(priors) => (
            format!("terminal_priors:{}", priors.terminal().0),
            crate::prior_document::encode(priors),
        ),
        EndpointData::Parameters(parameters) => (
            "parameters".to_owned(),
            crate::parameter_document::encode(parameters),
        ),
        EndpointData::Commodities(commodities) => {
            let documents = commodities
                .iter()
                .map(|commodity| CommodityDocument {
                    id: commodity.id().0,
                    name: commodity.name().to_owned(),
                    code: commodity.code().to_owned(),
                    available_live: commodity.available(UexEnvironment::Live),
                    average_buy: commodity
                        .average_price(UexEnvironment::Live, TradeSide::Buy)
                        .map(|price| price.to_string()),
                    average_sell: commodity
                        .average_price(UexEnvironment::Live, TradeSide::Sell)
                        .map(|price| price.to_string()),
                })
                .collect::<Vec<_>>();
            ("commodities".to_owned(), serde_json::to_string(&documents))
        }
        EndpointData::Terminals(terminals) => (
            "terminals".to_owned(),
            crate::terminal_document::encode(terminals),
        ),
        EndpointData::GameVersions(versions) => (
            "game_versions".to_owned(),
            serde_json::to_string(&GameVersionsDocument {
                live: versions.live.clone(),
                ptu: versions.ptu.clone(),
            }),
        ),
        EndpointData::StatusLevels(levels) => {
            if !crate::status_document::valid(levels) {
                return Err(StorageError::InvalidCache);
            }
            (
                "status_levels".to_owned(),
                crate::status_document::encode(levels),
            )
        }
    };
    Ok((endpoint, payload.map_err(|_| StorageError::InvalidCache)?))
}

impl ReferenceDataCache for SqliteReferenceCache {
    type Error = StorageError;

    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        load_references(&self.connection)
    }

    fn replace(&mut self, entry: &CachedReference) -> Result<(), Self::Error> {
        self.persist(entry, |_, _| Ok(()))
    }

    fn last_version_observation(&self) -> Result<Option<(Timestamp, GameVersions)>, Self::Error> {
        let last = self
            .connection
            .query_row(
                "SELECT last_ms,live,ptu FROM version_observations ORDER BY first_ms DESC LIMIT 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        GameVersions {
                            live: row.get(1)?,
                            ptu: row.get(2)?,
                        },
                    ))
                },
            )
            .optional()?;
        last.map(|(millis, pair)| {
            let at = u64::try_from(millis).map_err(|_| StorageError::InvalidCache)?;
            Ok((Timestamp::from_millis(at), pair))
        })
        .transpose()
    }

    fn commit_refresh(&mut self, entry: &CachedReference) -> Result<(), Self::Error> {
        self.persist(entry, crate::version_observations::record)
    }
}

impl SqliteReferenceCache {
    fn persist(
        &mut self,
        entry: &CachedReference,
        observe: impl FnOnce(&rusqlite::Transaction<'_>, &CachedReference) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let (endpoint, payload) = encode(entry.data())?;
        let transaction = self.connection.transaction()?;
        transaction.execute("INSERT INTO ref_cache(endpoint,fetched_at,payload) VALUES(?1,?2,?3) ON CONFLICT(endpoint) DO UPDATE SET fetched_at=excluded.fetched_at,payload=excluded.payload",(endpoint,entry.fetched_at().millis().to_string(),payload))?;
        match entry.data() {
            EndpointData::Commodities(commodities) => {
                transaction.execute("DELETE FROM ref_commodities", [])?;
                for commodity in commodities {
                    transaction.execute("INSERT INTO ref_commodities(id,name,code,available_live) VALUES(?1,?2,?3,?4)",
                        (commodity.id().0,commodity.name(),commodity.code(),commodity.available(UexEnvironment::Live)))?;
                }
            }
            EndpointData::Terminals(terminals) => {
                crate::migration::index_terminals(&transaction, terminals)?
            }
            EndpointData::GameVersions(_)
            | EndpointData::StatusLevels(_)
            | EndpointData::Parameters(_)
            | EndpointData::TerminalPriors(_) => {}
        }
        observe(&transaction, entry)?;
        crate::accepted_priors::refreshed(&transaction, entry.data())?;
        transaction.commit()?;
        Ok(())
    }
}

fn parse_average(value: Option<String>) -> Result<Option<PricePerScu>, StorageError> {
    value
        .map(|value| value.parse().map_err(|_| StorageError::InvalidCache))
        .transpose()
}

pub(crate) fn load_references(
    connection: &Connection,
) -> Result<Vec<CachedReference>, StorageError> {
    let mut entries = Vec::new();
    for endpoint in [
        "commodities",
        "game_versions",
        "status_levels",
        "terminals",
        "parameters",
    ] {
        let cached = connection
            .query_row(
                "SELECT fetched_at,payload FROM ref_cache WHERE endpoint=?1",
                [endpoint],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        if let Some((fetched_at, payload)) = cached {
            entries.push(CachedReference::new(
                timestamp(&fetched_at)?,
                decode(endpoint, &payload)?,
            ));
        }
    }
    let mut statement=connection.prepare("SELECT endpoint,fetched_at,payload FROM ref_cache WHERE endpoint GLOB 'terminal_priors:*' ORDER BY endpoint")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for record in rows {
        let (endpoint, fetched_at, payload) = record?;
        entries.push(CachedReference::new(
            timestamp(&fetched_at)?,
            decode(&endpoint, &payload)?,
        ));
    }
    Ok(entries)
}
