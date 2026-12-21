// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Format detection from the file content, never from the extension (R-CAP-8).

use super::model::HdrContainer;

/// The format a file's leading bytes identify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// PNG signature.
    Png,
    /// JPEG start-of-image marker followed by another marker.
    Jpeg,
    /// Windows bitmap file header.
    Bmp,
    /// A recognised HDR container.
    Hdr(HdrContainer),
    /// Anything else.
    Unknown,
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_SOI: &[u8] = b"\xff\xd8\xff";
const BMP_SIGNATURE: &[u8] = b"BM";
const JPEG_XR_SIGNATURES: [&[u8]; 2] = [b"II\xbc\x01", b"II\xbc\x00"];
const OPENEXR_SIGNATURE: &[u8] = b"\x76\x2f\x31\x01";
const FILE_TYPE: &[u8; 4] = b"ftyp";
const MIN_FILE_TYPE_LEN: usize = 16;
const AVIF_BRANDS: [&[u8; 4]; 2] = [b"avif", b"avis"];
const HEIF_BRANDS: [&[u8; 4]; 6] = [b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx"];
const BMP_HEADER_LEN: usize = 14;

pub(crate) fn incomplete_signature(bytes: &[u8]) -> bool {
    [PNG_SIGNATURE, JPEG_SOI, BMP_SIGNATURE, OPENEXR_SIGNATURE]
        .into_iter()
        .chain(JPEG_XR_SIGNATURES)
        .any(|signature| bytes.len() < signature.len() && signature.starts_with(bytes))
        || (bytes.starts_with(BMP_SIGNATURE) && bytes.len() < BMP_HEADER_LEN)
        || incomplete_file_type_box(bytes)
}

/// Identifies the format of `bytes` by its magic bytes.
#[must_use]
pub fn detect(bytes: &[u8]) -> Format {
    if bytes.starts_with(PNG_SIGNATURE) {
        return Format::Png;
    }
    if bytes.starts_with(JPEG_SOI) {
        return Format::Jpeg;
    }
    if JPEG_XR_SIGNATURES.iter().any(|sig| bytes.starts_with(sig)) {
        return Format::Hdr(HdrContainer::JpegXr);
    }
    if bytes.starts_with(OPENEXR_SIGNATURE) {
        return Format::Hdr(HdrContainer::OpenExr);
    }
    if let Some(container) = iso_bmff_container(bytes) {
        return Format::Hdr(container);
    }
    if bytes.starts_with(BMP_SIGNATURE) && bytes.len() >= BMP_HEADER_LEN {
        return Format::Bmp;
    }
    Format::Unknown
}

fn box_header(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let (size, payload) = bytes.split_first_chunk::<4>()?;
    Some((usize::try_from(u32::from_be_bytes(*size)).ok()?, payload))
}

fn incomplete_file_type_box(bytes: &[u8]) -> bool {
    let Some((len, kind)) = box_header(bytes) else {
        // A truncated big-endian size can still fit if its smallest completion fits.
        return u32::try_from(super::MAX_HEADER_BYTES)
            .is_ok_and(|limit| bytes <= limit.to_be_bytes().as_slice());
    };
    (MIN_FILE_TYPE_LEN..=super::MAX_HEADER_BYTES).contains(&len)
        && bytes.len() < len
        && (FILE_TYPE.starts_with(kind) || kind.starts_with(FILE_TYPE))
        && iso_bmff_container(bytes).is_none()
}

fn iso_bmff_container(bytes: &[u8]) -> Option<HdrContainer> {
    let (box_len, kind) = box_header(bytes)?;
    if !kind.starts_with(FILE_TYPE) {
        return None;
    }
    let end = box_len.min(bytes.len());
    let major: &[u8; 4] = bytes.get(8..12)?.try_into().ok()?;
    let compatible = bytes.get(MIN_FILE_TYPE_LEN..end).unwrap_or_default();
    let mut brands = std::iter::once(major).chain(compatible.as_chunks::<4>().0);
    if brands.clone().any(|brand| AVIF_BRANDS.contains(&brand)) {
        return Some(HdrContainer::Avif);
    }
    if brands.any(|brand| HEIF_BRANDS.contains(&brand)) {
        return Some(HdrContainer::Heif);
    }
    None
}
