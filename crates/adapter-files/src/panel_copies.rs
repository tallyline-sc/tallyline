// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One integrity-bound file per masked shop and location pair.

use crate::crop_directory::{Publication, check_directory, prepare_directory, publish};
use crate::file_metadata::regular_file;
use PanelCopyFailure::{MissingOrChanged, Unavailable};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::{CaptureId, ImageRaster};
use tallyline_workflows::api::PanelCopyStore;
use tallyline_workflows::api::model::{
    DraftPage, OcrPage, PanelCopyFailure, PanelLimits, PanelSpace, PanelView, SourceGeometry,
};

const VERIFY_BYTES: usize = 16 * 1024;
const MAGIC: &[u8; 8] = b"TLPNL001";
pub(crate) const DIGEST_BYTES: usize = 32;
const PIXEL_BYTES: usize = size_of::<u32>();
const DIMENSION_BYTES: usize = 4 * size_of::<u32>();
const HEADER_BYTES: usize = MAGIC.len() + 2 * DIGEST_BYTES + DIMENSION_BYTES;

/// Redacted evidence directory with a byte reserve and a per-write capacity measurement.
pub struct PanelCopies<F> {
    directory: PathBuf,
    reserve: u64,
    available: F,
}

impl<F: Fn(&Path) -> Option<u64>> PanelCopies<F> {
    /// Opens a private directory and binds the available-byte probe for that directory.
    ///
    /// # Errors
    /// Refuses unsafe directories or missing capacity for creating a new one.
    pub fn new(directory: PathBuf, reserve: u64, available: F) -> Result<Self, PanelCopyFailure> {
        let parent = crate::crop_directory::checked_parent(&directory).map_err(|_| Unavailable)?;
        match std::fs::symlink_metadata(&directory) {
            Ok(_) => check_directory(&directory).map_err(|_| Unavailable)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                check_capacity(available(parent), reserve, 0)?;
                prepare_directory(&directory).map_err(|_| Unavailable)?;
            }
            Err(_) => return Err(Unavailable),
        }
        Ok(Self {
            directory,
            reserve,
            available,
        })
    }
}

fn check_capacity(free: Option<u64>, reserve: u64, size: u64) -> Result<(), PanelCopyFailure> {
    match PanelSpace::for_write(free, reserve, size) {
        PanelSpace::Ready => Ok(()),
        PanelSpace::Low => Err(PanelCopyFailure::LowSpace { write_bytes: size }),
        PanelSpace::Unknown => Err(PanelCopyFailure::SpaceUnknown { write_bytes: size }),
    }
}

fn pair_path(directory: &Path, digest: ImageHash) -> PathBuf {
    let hash = crate::crop_directory::digest_name(digest);
    directory.join(format!("{hash}.pair"))
}

impl<F: Fn(&Path) -> Option<u64>> PanelCopyStore for PanelCopies<F> {
    fn save_pair(&mut self, page: &DraftPage) -> Result<ImageHash, PanelCopyFailure> {
        let bytes = encode(page)?;
        let digest = ImageHash::new(Sha256::digest(&bytes).into());
        let path = pair_path(&self.directory, digest);
        check_directory(&self.directory).map_err(|_| Unavailable)?;
        match std::fs::symlink_metadata(&path) {
            Ok(_) => {
                verify_existing(&path, &bytes)?;
                return Ok(digest);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(Unavailable),
        }
        check_capacity(
            (self.available)(&self.directory),
            self.reserve,
            bytes.len() as u64,
        )?;
        match publish(&path, &bytes, Publication::NewPair) {
            Ok(()) => (),
            Err(tallyline_workflows::api::WorkingCopyFailure::MissingOrChanged) => {
                check_directory(&self.directory).map_err(|_| Unavailable)?;
                if !std::fs::symlink_metadata(&path).is_ok_and(|metadata| regular_file(&metadata)) {
                    return Err(Unavailable);
                }
                verify_existing(&path, &bytes)?;
            }
            Err(_) => return Err(Unavailable),
        }
        Ok(digest)
    }

    fn verify_pair(&self, digest: ImageHash) -> Result<(), PanelCopyFailure> {
        check_directory(&self.directory).map_err(|_| Unavailable)?;
        let (file, length) = open_bounded(&pair_path(&self.directory, digest))?;
        let mut reader = file.take(length + 1);
        let mut hash = Sha256::new();
        let mut buffer = [0; VERIFY_BYTES];
        loop {
            let count = reader.read(&mut buffer).map_err(|_| MissingOrChanged)?;
            if count == 0 {
                break;
            }
            hash.update(buffer.get(..count).ok_or(MissingOrChanged)?);
        }
        if reader.limit() != 1 || ImageHash::new(hash.finalize().into()) != digest {
            return Err(MissingOrChanged);
        }
        Ok(())
    }

    fn load_pair(
        &self,
        capture: CaptureId,
        digest: ImageHash,
        geometry: &SourceGeometry,
    ) -> Result<PanelView, PanelCopyFailure> {
        read_pair(&self.directory, capture, digest, geometry)
    }
}

/// Reads a saved page from the existing private panel directory below the application data root.
///
/// # Errors
/// Rejects missing or changed pairs without creating directories or opening original images.
pub fn read_ocr_panels(data: &Path, page: &OcrPage) -> Result<PanelView, PanelCopyFailure> {
    read_pair(
        &data.join("panels"),
        page.image.origin().id,
        page.digest,
        &page.geometry,
    )
}

fn read_pair(
    directory: &Path,
    capture: CaptureId,
    digest: ImageHash,
    geometry: &SourceGeometry,
) -> Result<PanelView, PanelCopyFailure> {
    check_directory(directory).map_err(|_| Unavailable)?;
    let bytes = read_bounded(&pair_path(directory, digest))?;
    if ImageHash::new(Sha256::digest(&bytes).into()) != digest {
        return Err(MissingOrChanged);
    }
    decode(&bytes, capture, geometry)
}

fn geometry_digest(source: &SourceGeometry) -> [u8; DIGEST_BYTES] {
    let mut geometry = Sha256::new();
    for edge in source
        .dimensions()
        .into_iter()
        .chain(source.shop().into_iter().flatten())
        .chain(source.location().into_iter().flatten())
        .chain([source.header_bottom()])
    {
        geometry.update(edge.to_be_bytes());
    }
    geometry.finalize().into()
}

fn encode(page: &DraftPage) -> Result<Vec<u8>, PanelCopyFailure> {
    let panels = page.panels();
    let source = panels
        .source_geometry()
        .ok_or(PanelCopyFailure::UnverifiedScale)?;
    let shop = panels.shop().raster();
    let location = panels.location().raster();
    let pixels = shop.argb().len() + location.argb().len();
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(HEADER_BYTES + pixels * PIXEL_BYTES)
        .map_err(|_| Unavailable)?;
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(page.source().capture().as_sha256());
    bytes.extend_from_slice(&geometry_digest(source));
    for image in [shop, location] {
        bytes.extend_from_slice(&image.width().to_be_bytes());
        bytes.extend_from_slice(&image.height().to_be_bytes());
    }
    for pixel in shop.argb().iter().chain(location.argb()) {
        bytes.extend_from_slice(&pixel.to_be_bytes());
    }
    Ok(bytes)
}

pub(crate) fn pair_length(metadata: &std::fs::Metadata) -> Result<u64, PanelCopyFailure> {
    let length = pending_length(metadata)?;
    let payload = length
        .checked_sub(HEADER_BYTES as u64)
        .ok_or(MissingOrChanged)?;
    let stride = PIXEL_BYTES as u64;
    if payload < 2 * stride || !payload.is_multiple_of(stride) {
        return Err(MissingOrChanged);
    }
    Ok(length)
}

pub(crate) fn pending_length(metadata: &std::fs::Metadata) -> Result<u64, PanelCopyFailure> {
    let length = metadata.len();
    let limit =
        HEADER_BYTES as u64 + PanelLimits::default().max_total_pixels() * PIXEL_BYTES as u64;
    if !regular_file(metadata) || length > limit {
        return Err(MissingOrChanged);
    }
    Ok(length)
}

fn open_bounded(path: &Path) -> Result<(std::fs::File, u64), PanelCopyFailure> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| MissingOrChanged)?;
    let length = pair_length(&metadata)?;
    let file = std::fs::File::open(path).map_err(|_| MissingOrChanged)?;
    let opened = file.metadata().map_err(|_| MissingOrChanged)?;
    if !regular_file(&opened) || opened.len() != length {
        return Err(MissingOrChanged);
    }
    Ok((file, length))
}

fn verify_existing(path: &Path, expected: &[u8]) -> Result<(), PanelCopyFailure> {
    let (mut file, length) = open_bounded(path)?;
    if length != expected.len() as u64 {
        return Err(MissingOrChanged);
    }
    let mut buffer = [0; VERIFY_BYTES];
    for chunk in expected.chunks(VERIFY_BYTES) {
        let target = buffer.get_mut(..chunk.len()).ok_or(MissingOrChanged)?;
        file.read_exact(target).map_err(|_| MissingOrChanged)?;
        if chunk != target {
            return Err(MissingOrChanged);
        }
    }
    if file.read(&mut [0]).map_err(|_| MissingOrChanged)? != 0 {
        return Err(MissingOrChanged);
    }
    Ok(())
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, PanelCopyFailure> {
    let (file, length) = open_bounded(path)?;
    let capacity = usize::try_from(length + 1).map_err(|_| MissingOrChanged)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(capacity).map_err(|_| Unavailable)?;
    let count = file
        .take(length + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| MissingOrChanged)?;
    if count as u64 != length {
        return Err(MissingOrChanged);
    }
    Ok(bytes)
}

fn decode(
    bytes: &[u8],
    capture: CaptureId,
    geometry: &SourceGeometry,
) -> Result<PanelView, PanelCopyFailure> {
    let body = bytes
        .strip_prefix(MAGIC)
        .and_then(|body| body.strip_prefix(capture.as_sha256()))
        .and_then(|body| body.strip_prefix(&geometry_digest(geometry)))
        .ok_or(MissingOrChanged)?;
    let (sizes, payload) = body
        .split_first_chunk::<DIMENSION_BYTES>()
        .ok_or(MissingOrChanged)?;
    let ([w, h, x, y], []) = sizes.as_chunks::<4>() else {
        return Err(MissingOrChanged);
    };
    let [width, height, other_width, other_height] = [*w, *h, *x, *y].map(u32::from_be_bytes);
    if [width, height] != geometry.shop_dimensions()
        || [other_width, other_height] != geometry.location_dimensions()
    {
        return Err(MissingOrChanged);
    }
    let shop_bytes = raster_bytes(width, height)?;
    let location_bytes = raster_bytes(other_width, other_height)?;
    if payload.len() != shop_bytes + location_bytes {
        return Err(MissingOrChanged);
    }
    let (shop, location) = payload.split_at(shop_bytes);
    Ok(PanelView {
        shop: raster(shop, width, height)?,
        location: raster(location, other_width, other_height)?,
    })
}

fn raster_bytes(width: u32, height: u32) -> Result<usize, PanelCopyFailure> {
    let range = 1..=PanelLimits::default().max_side();
    if !range.contains(&width) || !range.contains(&height) {
        return Err(MissingOrChanged);
    }
    Ok(width as usize * height as usize * PIXEL_BYTES)
}

fn raster(bytes: &[u8], width: u32, height: u32) -> Result<ImageRaster, PanelCopyFailure> {
    let (words, tail) = bytes.as_chunks::<PIXEL_BYTES>();
    if !tail.is_empty() {
        return Err(MissingOrChanged);
    }
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(words.len())
        .map_err(|_| Unavailable)?;
    pixels.extend(words.iter().copied().map(u32::from_be_bytes));
    ImageRaster::new(width, height, pixels).map_err(|_| MissingOrChanged)
}
