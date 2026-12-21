// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission of the private, statically linked MSI path check without executing it.

use crate::build_code;
use crate::hashlist;
use std::io;
use std::path::{self, Path};

pub(super) const PATH: &str = "installer/tallyline-msi-path.exe";
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const SYSTEM_LIBRARIES: &[&[u8]] = &[
    b"advapi32.dll",
    b"api-ms-win-core-synch-l1-2-0.dll",
    b"bcryptprimitives.dll",
    b"kernel32.dll",
    b"ktmw32.dll",
    b"ntdll.dll",
    b"user32.dll",
];

pub(super) fn read(root: &Path) -> io::Result<Vec<u8>> {
    let source = path::absolute(root.join(PATH))?;
    build_code::reject_links(&source)
        .map_err(|error| io::Error::other(format!("MSI path helper is unavailable: {error}")))?;
    let bytes = super::bounded_file(&source, MAX_BYTES)
        .map_err(|error| io::Error::new(error.kind(), format!("MSI path helper: {error}")))?;
    validate_image(&bytes).ok_or_else(|| {
        io::Error::other("MSI path helper must be an AMD64 GUI executable with approved imports")
    })?;
    Ok(bytes)
}

pub(super) fn read_sealed(root: &Path, digest: &str) -> io::Result<Vec<u8>> {
    let bytes = read(root)?;
    if hashlist::sha256_hex(&bytes) != digest {
        return Err(io::Error::other("MSI path helper differs from its seal"));
    }
    Ok(bytes)
}

const PE_POINTER: usize = 0x3c;
const AMD64_SIGNATURE: &[u8] = b"PE\0\0\x64\x86";
const SECTION_COUNT: usize = 6;
const OPTIONAL_LENGTH: usize = 20;
const CHARACTERISTICS: usize = 22;
const COFF_END: usize = 24;
const EXECUTABLE: u16 = 0x0002;
const DLL: u16 = 0x2000;
const PE32_PLUS: u16 = 0x20b;
const WINDOWS_GUI: u16 = 2;
const ENTRY_POINT: usize = 16;
const SUBSYSTEM: usize = 68;
const DIRECTORY_COUNT_OFFSET: usize = 108;
const DIRECTORY_COUNT: usize = 16;
const DIRECTORIES: usize = 112;
const DIRECTORY_LENGTH: usize = 4;
const DIRECTORY_SIZE: usize = 8;
const OPTIONAL_SIZE: usize = DIRECTORIES + DIRECTORY_COUNT * DIRECTORY_SIZE;
const IMPORTS: usize = DIRECTORIES + DIRECTORY_SIZE;
const DELAY_IMPORTS: usize = DIRECTORIES + 13 * DIRECTORY_SIZE;
const SECTION_SIZE: usize = 40;
const MAX_SECTIONS: usize = 96;
const VIRTUAL_SIZE: usize = 8;
const VIRTUAL_ADDRESS: usize = 12;
const RAW_SIZE: usize = 16;
const RAW_OFFSET: usize = 20;
const LIBRARY_NAME: usize = 12;
const DESCRIPTOR_SIZE: usize = 20;

fn validate_image(bytes: &[u8]) -> Option<()> {
    let header = bytes.get(number(bytes, PE_POINTER)?..)?;
    let count = usize::from(word(header, SECTION_COUNT)?);
    let flags = word(header, CHARACTERISTICS)?;
    if !bytes.starts_with(b"MZ")
        || !header.starts_with(AMD64_SIGNATURE)
        || !(1..=MAX_SECTIONS).contains(&count)
        || flags & (EXECUTABLE | DLL) != EXECUTABLE
        || usize::from(word(header, OPTIONAL_LENGTH)?) != OPTIONAL_SIZE
    {
        return None;
    }
    let optional = header.get(COFF_END..COFF_END + OPTIONAL_SIZE)?;
    if word(optional, 0)? != PE32_PLUS
        || word(optional, SUBSYSTEM)? != WINDOWS_GUI
        || number(optional, DIRECTORY_COUNT_OFFSET)? != DIRECTORY_COUNT
        || number(optional, DELAY_IMPORTS)? != 0
        || number(optional, DELAY_IMPORTS + DIRECTORY_LENGTH)? != 0
    {
        return None;
    }
    let sections = header
        .get(COFF_END + OPTIONAL_SIZE..)?
        .get(..count * SECTION_SIZE)?;
    let image = Image { bytes, sections };
    image.at(number(optional, ENTRY_POINT)?)?;
    let imports = image.at(number(optional, IMPORTS)?)?;
    let size = number(optional, IMPORTS + DIRECTORY_LENGTH)?;
    check_imports(&image, imports.get(..size)?)
}

struct Image<'a> {
    bytes: &'a [u8],
    sections: &'a [u8],
}

impl Image<'_> {
    fn at(&self, address: usize) -> Option<&[u8]> {
        let mut found = None;
        for section in self.sections.as_chunks::<SECTION_SIZE>().0 {
            let start = number(section, VIRTUAL_ADDRESS)?;
            let length = number(section, VIRTUAL_SIZE)?.min(number(section, RAW_SIZE)?);
            if !(start..start.checked_add(length)?).contains(&address) {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let raw = number(section, RAW_OFFSET)?;
            let data = self.bytes.get(raw..raw.checked_add(length)?)?;
            found = Some(data.get(address - start..)?);
        }
        found
    }
}

fn check_imports(image: &Image<'_>, imports: &[u8]) -> Option<()> {
    let (entries, end) = imports.split_last_chunk::<DESCRIPTOR_SIZE>()?;
    let (entries, tail) = entries.as_chunks::<DESCRIPTOR_SIZE>();
    if *end != [0; DESCRIPTOR_SIZE] || entries.is_empty() || !tail.is_empty() {
        return None;
    }
    for entry in entries {
        let name = image.at(number(entry, LIBRARY_NAME)?)?;
        if !SYSTEM_LIBRARIES.iter().any(|library| {
            name.get(..library.len())
                .is_some_and(|text| text.eq_ignore_ascii_case(library))
                && name.get(library.len()) == Some(&0)
        }) {
            return None;
        }
    }
    Some(())
}

fn word(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*bytes.get(offset..)?.first_chunk()?))
}

fn number(bytes: &[u8], offset: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(*bytes.get(offset..)?.first_chunk()?)).ok()
}
