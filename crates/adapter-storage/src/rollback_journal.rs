// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded checks for a single-database SQLite rollback journal and its recovered pages.

use crate::api::StorageError;
use std::fs::File;
use std::io::{BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

const MAGIC: [u8; 8] = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];
const HEADER_BYTES: u64 = 28;
const RECORD_OVERHEAD: u64 = 8;
const MAX_PAGE_BYTES: u32 = 65_536;
const MAX_SECTOR_BYTES: u32 = 65_536;
const LOCK_BYTE: u32 = 0x4000_0000;
const CHECKSUM_STRIDE: usize = 200;

/// Refuses a damaged prefix even when SQLite would treat the journal as cold.
pub(super) fn require_header(path: &Path) -> Result<(), StorageError> {
    let mut journal = File::open(path).map_err(StorageError::Filesystem)?;
    if bytes::<8>(&mut journal)? != MAGIC {
        return Err(StorageError::InvalidCache);
    }
    Ok(())
}

/// Checks a private journal copy before SQLite can follow a super-journal reference.
///
/// # Errors
/// Returns an inaccessible file or an incomplete, inconsistent or unsupported journal.
pub(crate) fn validate(path: &Path, database_size: u64) -> Result<(), StorageError> {
    scan(path, database_size, |_, _| Ok(())).map(|_| ())
}

/// Compares every recorded page with the closed, recovered database.
///
/// # Errors
/// Returns an inaccessible file, invalid journal or inconsistent recovery.
pub(crate) fn verify(journal: &Path, recovered: &Path) -> Result<(), StorageError> {
    let mut database = File::open(recovered).map_err(StorageError::Filesystem)?;
    let size = database.metadata().map_err(StorageError::Filesystem)?.len();
    let mut actual = Vec::new();
    let layout = scan(journal, size, |offset, expected| {
        seek(&mut database, offset)?;
        actual.resize(expected.len(), 0);
        database.read_exact(&mut actual).map_err(read_error)?;
        if actual != expected {
            return Err(StorageError::InvalidCache);
        }
        Ok(())
    })?;
    if size != layout.original_size() {
        return Err(StorageError::InvalidCache);
    }
    database.rewind().map_err(StorageError::Filesystem)?;
    layout.check_database_header(&mut database)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Layout {
    pages: u32,
    sector_bytes: u32,
    page_bytes: u32,
}

impl Layout {
    fn original_size(self) -> u64 {
        u64::from(self.pages) * u64::from(self.page_bytes)
    }

    fn check(self, database_size: u64) -> Result<(), StorageError> {
        if !(512..=MAX_PAGE_BYTES).contains(&self.page_bytes)
            || !self.page_bytes.is_power_of_two()
            || !(32..=MAX_SECTOR_BYTES).contains(&self.sector_bytes)
            || !self.sector_bytes.is_power_of_two()
            || !(1..u32::MAX).contains(&self.pages)
            || self.original_size() > database_size
            || !database_size.is_multiple_of(u64::from(self.page_bytes))
        {
            return Err(StorageError::InvalidCache);
        }
        Ok(())
    }

    fn check_database_header(self, reader: &mut impl Read) -> Result<(), StorageError> {
        let signature = bytes::<16>(reader)?;
        let page_bytes = match u16::from_be_bytes(bytes(reader)?) {
            1 => MAX_PAGE_BYTES,
            size => u32::from(size),
        };
        if signature != *b"SQLite format 3\0"
            || page_bytes != self.page_bytes
            || bytes::<2>(reader)? != [1, 1]
        {
            return Err(StorageError::InvalidCache);
        }
        Ok(())
    }
}

struct Header {
    magic: [u8; 8],
    records: u32,
    seed: u32,
    layout: Layout,
}

impl Header {
    fn read(reader: &mut impl Read) -> Result<Self, StorageError> {
        Ok(Self {
            magic: bytes(reader)?,
            records: number(reader)?,
            seed: number(reader)?,
            layout: Layout {
                pages: number(reader)?,
                sector_bytes: number(reader)?,
                page_bytes: number(reader)?,
            },
        })
    }

    fn check_page(&self, reader: &mut impl Read, page: &mut [u8]) -> Result<u64, StorageError> {
        let index = number(reader)?;
        if !(1..=self.layout.pages).contains(&index)
            || index == LOCK_BYTE / self.layout.page_bytes + 1
        {
            return Err(StorageError::InvalidCache);
        }
        reader.read_exact(page).map_err(read_error)?;
        let mut checksum = self.seed;
        for &[byte, ..] in page.as_rchunks::<CHECKSUM_STRIDE>().1 {
            checksum = checksum.wrapping_add(u32::from(byte));
        }
        if number(reader)? != checksum {
            return Err(StorageError::InvalidCache);
        }
        if index == 1 {
            self.layout.check_database_header(&mut &*page)?;
        }
        Ok(u64::from(index - 1) * u64::from(self.layout.page_bytes))
    }

    fn payload(&self, available: &mut u32, remaining: u64) -> Result<u64, StorageError> {
        let size = u64::from(self.records) * (u64::from(self.layout.page_bytes) + RECORD_OVERHEAD);
        if self.magic != MAGIC || size > remaining {
            return Err(StorageError::InvalidCache);
        }
        *available = available
            .checked_sub(self.records)
            .ok_or(StorageError::InvalidCache)?;
        Ok(size)
    }

    /// A cache spill can leave one final unsynchronised segment outside SQLite playback.
    fn check_spill(
        &self,
        reader: &mut impl Read,
        remaining: u64,
        available: u32,
        page: &mut [u8],
        compare: &mut impl FnMut(u64, &[u8]) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let stride = u64::from(self.layout.page_bytes) + RECORD_OVERHEAD;
        let count = remaining / stride;
        if !remaining.is_multiple_of(stride) || count > u64::from(available) {
            return Err(StorageError::InvalidCache);
        }
        for _ in 0..count {
            let offset = self.check_page(reader, page)?;
            compare(offset, page)?;
        }
        Ok(())
    }
}

struct RollbackJournal {
    reader: BufReader<File>,
    length: u64,
}

impl RollbackJournal {
    fn open(path: &Path) -> Result<Self, StorageError> {
        let mut file = File::open(path).map_err(StorageError::Filesystem)?;
        let length = file.metadata().map_err(StorageError::Filesystem)?.len();
        if length < HEADER_BYTES {
            return Err(StorageError::InvalidCache);
        }
        file.seek(SeekFrom::End(-8))
            .map_err(StorageError::Filesystem)?;
        if bytes::<8>(&mut file)? == MAGIC {
            return Err(StorageError::InvalidCache);
        }
        file.rewind().map_err(StorageError::Filesystem)?;
        Ok(Self {
            reader: BufReader::new(file),
            length,
        })
    }

    fn records(&mut self, offset: u64, sector_bytes: u64) -> Result<u64, StorageError> {
        let start = offset
            .checked_add(sector_bytes)
            .ok_or(StorageError::InvalidCache)?;
        let remaining = self
            .length
            .checked_sub(start)
            .ok_or(StorageError::InvalidCache)?;
        seek(&mut self.reader, start)?;
        Ok(remaining)
    }

    fn next_header(&mut self, end: u64, sector: u64) -> Result<(u64, Header), StorageError> {
        let offset = end
            .checked_next_multiple_of(sector)
            .ok_or(StorageError::InvalidCache)?;
        seek(&mut self.reader, offset)?;
        Ok((offset, Header::read(&mut self.reader)?))
    }
}

fn scan(
    path: &Path,
    database_size: u64,
    mut compare: impl FnMut(u64, &[u8]) -> Result<(), StorageError>,
) -> Result<Layout, StorageError> {
    let mut journal = RollbackJournal::open(path)?;
    let mut header = Header::read(&mut journal.reader)?;
    let layout = header.layout;
    layout.check(database_size)?;
    let sector = u64::from(layout.sector_bytes);
    let size = usize::try_from(layout.page_bytes).map_err(|_| StorageError::InvalidCache)?;
    let mut page = vec![0; size];
    let mut available = layout.pages;
    let mut offset = 0;
    loop {
        if header.layout != layout {
            return Err(StorageError::InvalidCache);
        }
        let remaining = journal.records(offset, sector)?;
        if header.magic == [0; 8] && header.records == 0 && offset != 0 {
            header.check_spill(
                &mut journal.reader,
                remaining,
                available,
                &mut page,
                &mut compare,
            )?;
            break;
        }
        let payload = header.payload(&mut available, remaining)?;
        for _ in 0..header.records {
            let position = header.check_page(&mut journal.reader, &mut page)?;
            compare(position, &page)?;
        }
        if payload == remaining {
            break;
        }
        (offset, header) = journal.next_header(journal.length - remaining + payload, sector)?;
    }
    if available == layout.pages {
        return Err(StorageError::InvalidCache);
    }
    Ok(layout)
}

fn seek(reader: &mut impl Seek, offset: u64) -> Result<(), StorageError> {
    reader
        .seek(SeekFrom::Start(offset))
        .map_err(StorageError::Filesystem)?;
    Ok(())
}

fn number(reader: &mut impl Read) -> Result<u32, StorageError> {
    Ok(u32::from_be_bytes(bytes(reader)?))
}

fn bytes<const N: usize>(reader: &mut impl Read) -> Result<[u8; N], StorageError> {
    let mut buffer = [0; N];
    reader.read_exact(&mut buffer).map_err(read_error)?;
    Ok(buffer)
}

fn read_error(error: std::io::Error) -> StorageError {
    if error.kind() == ErrorKind::UnexpectedEof {
        StorageError::InvalidCache
    } else {
        StorageError::Filesystem(error)
    }
}
