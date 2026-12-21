// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private admission copies for a single interrupted SQLite database.

use crate::api::StorageError;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const BUFFER_BYTES: usize = 16 * 1024;

pub(super) struct Pair<'a> {
    pub(super) database: &'a Path,
    pub(super) journal: PathBuf,
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

fn length(path: &Path) -> io::Result<Option<u64>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(ErrorKind::InvalidData.into());
        }
    }
    if !metadata.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(Some(metadata.len()))
}

impl<'a> Pair<'a> {
    pub(super) fn new(database: &'a Path) -> Self {
        Self {
            database,
            journal: sidecar(database, "-journal"),
        }
    }

    pub(super) fn lengths(&self) -> io::Result<Option<Sizes>> {
        let Some(journal) = length(&self.journal)? else {
            return Ok(None);
        };
        let database = length(self.database)?
            .filter(|size| *size > 0)
            .ok_or(ErrorKind::InvalidData)?;
        for suffix in ["-wal", "-shm"] {
            if length(&sidecar(self.database, suffix))?.is_some() {
                return Err(ErrorKind::InvalidData.into());
            }
        }
        Ok(Some(Sizes { database, journal }))
    }

    pub(super) fn check_links(&self, count: fn(&File) -> io::Result<u64>) -> io::Result<()> {
        for path in [self.database, &self.journal] {
            if count(&File::open(path)?)? != 1 {
                return Err(ErrorKind::InvalidData.into());
            }
        }
        Ok(())
    }

    fn transfer(
        &self,
        sizes: Sizes,
        database: impl Write,
        journal: impl Write,
    ) -> io::Result<Identity> {
        Ok(Identity {
            database: stream(self.database, sizes.database, database)?,
            journal: stream(&self.journal, sizes.journal, journal)?,
        })
    }

    pub(super) fn matches(&self, sizes: Sizes, identity: &Identity) -> io::Result<bool> {
        Ok(self.lengths()? == Some(sizes)
            && &self.transfer(sizes, io::sink(), io::sink())? == identity
            && self.lengths()? == Some(sizes))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Sizes {
    pub(super) database: u64,
    journal: u64,
}

impl Sizes {
    pub(super) fn fits(self, available: Option<u64>) -> bool {
        self.database
            .checked_add(self.journal)
            .and_then(|bytes| bytes.checked_add(self.database))
            .zip(available)
            .is_some_and(|(required, free)| required <= free)
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Identity {
    database: [u8; 32],
    journal: [u8; 32],
}

fn stream(path: &Path, size: u64, mut target: impl Write) -> io::Result<[u8; 32]> {
    let mut reader = File::open(path)?.take(size);
    let mut digest = Sha256::new();
    let mut buffer = [0; BUFFER_BYTES];
    while reader.limit() > 0 {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let bytes = buffer.get(..count).ok_or(ErrorKind::InvalidData)?;
        target.write_all(bytes)?;
        digest.update(bytes);
    }
    if reader.into_inner().metadata()?.len() != size {
        return Err(ErrorKind::InvalidData.into());
    }
    target.flush()?;
    Ok(digest.finalize().into())
}

fn create(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.write(true).create_new(true).open(path)
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Removes only the files created here, including when a copy or SQLite check fails.
pub(super) fn with_copy<T>(
    directory: &Path,
    original: &Pair<'_>,
    sizes: Sizes,
    check: impl FnOnce(&Pair<'_>) -> Result<T, StorageError>,
) -> Result<(T, Identity), StorageError> {
    let root = directory.join("rollback-check");
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    builder.create(&root).map_err(StorageError::Filesystem)?;
    let path = root.join("probe.db");
    let probe = Pair::new(&path);
    let result = with_file(&path, |database| {
        with_file(&probe.journal, |journal| {
            let identity = original
                .transfer(sizes, database, journal)
                .map_err(StorageError::Filesystem)?;
            Ok((check(&probe)?, identity))
        })
    });
    fs::remove_dir(&root).map_err(StorageError::Filesystem)?;
    result
}

fn with_file<T>(
    path: &Path,
    operation: impl FnOnce(File) -> Result<T, StorageError>,
) -> Result<T, StorageError> {
    let file = create(path).map_err(StorageError::Filesystem)?;
    let result = operation(file);
    remove(path).map_err(StorageError::Filesystem)?;
    result
}
