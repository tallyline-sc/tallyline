// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Integrity-bound private region files in the application data directory.

use crate::api::model::AttachmentPreview;
use crate::crop_directory::{Publication, check_directory, prepare_directory, publish};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tallyline_reporting::api::model::{AttachmentBinding, ImageHash, ManualAttachment, Report};
use tallyline_shared_kernel::api::model::{ImageRaster, ReportId, Timestamp};
use tallyline_workflows::api::{WorkingCopyFailure, WorkingCopyStore};

const MAGIC: &[u8; 8] = b"TLCRP001";
const HEADER_BYTES: usize = 56;
const MAX_PIXELS: usize = 100_000_000;
const HASH_BUFFER_BYTES: usize = 16 * 1024;
const STAMP_LIFETIME: Duration = Duration::from_secs(60);

/// Owns confirmed manual regions under one private application data directory.
/// Draft working copies are retained; this store never performs automatic deletion.
pub struct ManualWorkingCopies {
    directory: PathBuf,
}
impl ManualWorkingCopies {
    /// Creates or checks an absolute private directory without following a directory link.
    /// Windows inherits the application data directory ACL; Unix requires owner-only access.
    ///
    /// # Errors
    /// Refuses relative, linked, shared or inaccessible directories.
    pub fn new(directory: PathBuf) -> Result<Self, WorkingCopyFailure> {
        prepare_directory(&directory)?;
        Ok(Self { directory })
    }

    /// Checks a passive offer, reusing an unchanged file's result for at most one minute.
    ///
    /// # Errors
    /// Refuses unconfirmed, missing, oversized or altered private regions.
    pub fn check_crop(
        &self,
        attachment: ManualAttachment,
        now: Timestamp,
        cache: &mut CropCheck,
    ) -> Result<(), WorkingCopyFailure> {
        let previous = cache.0.take();
        let (path, digest) = self.locate(attachment)?;
        let metadata = checked_metadata(&path)?;
        let Ok(modified) = metadata.modified() else {
            return read_crop(&path, attachment.binding(), digest, None);
        };
        let stamp = CropStamp {
            path,
            attachment,
            modified,
            bytes: metadata.len(),
        };
        if let Some(check) = previous
            && check.stamp == stamp
            && check.at <= now
            && check
                .at
                .checked_add(STAMP_LIFETIME)
                .is_some_and(|end| now < end)
        {
            let result = check.result;
            cache.0 = Some(check);
            return result;
        }
        let result = read_crop(&stamp.path, attachment.binding(), digest, None);
        cache.0 = Some(CheckedCrop {
            stamp,
            at: now,
            result,
        });
        result
    }

    fn locate(
        &self,
        attachment: ManualAttachment,
    ) -> Result<(PathBuf, ImageHash), WorkingCopyFailure> {
        let owner = attachment
            .working_copy_owner()
            .ok_or(WorkingCopyFailure::MissingOrChanged)?;
        let digest = attachment
            .working_copy()
            .ok_or(WorkingCopyFailure::MissingOrChanged)?;
        if !attachment.preview_confirmed() {
            return Err(WorkingCopyFailure::Unconfirmed);
        }
        check_directory(&self.directory)?;
        Ok((self.path(owner, digest), digest))
    }

    fn path(&self, owner: ReportId, hash: ImageHash) -> PathBuf {
        let digest = crate::crop_directory::digest_name(hash);
        self.directory
            .join(format!("report-{}-{digest}.crop", owner.0))
    }
}
impl WorkingCopyStore for ManualWorkingCopies {
    fn save(
        &mut self,
        report: &Report,
        raster: &ImageRaster,
    ) -> Result<ImageHash, WorkingCopyFailure> {
        let attachment = report.attachment().ok_or(WorkingCopyFailure::Unconfirmed)?;
        let [_, _, width, height] = attachment.binding().region().rectangle();
        if !attachment.preview_confirmed()
            || (width, height) != (raster.width(), raster.height())
            || raster.argb().len() > MAX_PIXELS
        {
            return Err(WorkingCopyFailure::Unconfirmed);
        }
        check_directory(&self.directory)?;
        let mut bytes = Vec::with_capacity(HEADER_BYTES + raster.argb().len() * 4);
        bytes.extend_from_slice(&crop_header(attachment.binding()));
        for pixel in raster.argb() {
            bytes.extend_from_slice(&pixel.to_be_bytes());
        }
        let digest = ImageHash::new(Sha256::digest(&bytes).into());
        if attachment
            .working_copy()
            .is_some_and(|known| known != digest)
        {
            return Err(WorkingCopyFailure::MissingOrChanged);
        }
        let destination = self.path(report.id(), digest);
        if read_crop(&destination, attachment.binding(), digest, None).is_ok() {
            return Ok(digest);
        }
        publish(&destination, &bytes, Publication::ReplaceConfirmedCrop)?;
        Ok(digest)
    }
    fn load(&mut self, report: &Report) -> Result<ImageRaster, WorkingCopyFailure> {
        let attachment = report
            .attachment()
            .ok_or(WorkingCopyFailure::MissingOrChanged)?;
        let (path, digest) = self.locate(attachment)?;
        let [_, _, width, height] = attachment.binding().region().rectangle();
        let mut bytes = Vec::new();
        read_crop(&path, attachment.binding(), digest, Some(&mut bytes))?;
        let raster = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_be_bytes(*chunk))
            .collect();
        ImageRaster::new(width, height, raster).map_err(|_| WorkingCopyFailure::MissingOrChanged)
    }

    fn verify(&mut self, report: &Report) -> Result<(), WorkingCopyFailure> {
        let attachment = report
            .attachment()
            .ok_or(WorkingCopyFailure::MissingOrChanged)?;
        let (path, digest) = self.locate(attachment)?;
        read_crop(&path, attachment.binding(), digest, None)
    }
}

/// In-memory result for one passive copy offer. Commands never consult this cache.
#[derive(Default)]
pub struct CropCheck(Option<CheckedCrop>);

struct CheckedCrop {
    stamp: CropStamp,
    at: Timestamp,
    result: Result<(), WorkingCopyFailure>,
}

#[derive(PartialEq, Eq)]
struct CropStamp {
    path: PathBuf,
    attachment: ManualAttachment,
    modified: SystemTime,
    bytes: u64,
}

fn crop_header(binding: AttachmentBinding) -> Vec<u8> {
    let mut header = Vec::with_capacity(HEADER_BYTES);
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&binding.image().bytes());
    for coordinate in binding.region().rectangle() {
        header.extend_from_slice(&coordinate.to_be_bytes());
    }
    header
}

fn checked_metadata(path: &Path) -> Result<std::fs::Metadata, WorkingCopyFailure> {
    let metadata =
        std::fs::symlink_metadata(path).map_err(|_| WorkingCopyFailure::MissingOrChanged)?;
    if !metadata.is_file()
        || crate::file_metadata::linked(&metadata)
        || metadata.len() > (HEADER_BYTES + MAX_PIXELS * 4) as u64
    {
        return Err(WorkingCopyFailure::MissingOrChanged);
    }
    Ok(metadata)
}

fn read_crop(
    path: &Path,
    binding: AttachmentBinding,
    digest: ImageHash,
    mut pixels: Option<&mut Vec<u8>>,
) -> Result<(), WorkingCopyFailure> {
    let [_, _, width, height] = binding.region().rectangle();
    let count = u64::from(width) * u64::from(height);
    if count > MAX_PIXELS as u64 || checked_metadata(path)?.len() != HEADER_BYTES as u64 + count * 4
    {
        return Err(WorkingCopyFailure::MissingOrChanged);
    }
    let mut file = std::fs::File::open(path).map_err(|_| WorkingCopyFailure::MissingOrChanged)?;
    let mut header = [0; HEADER_BYTES];
    file.read_exact(&mut header)
        .map_err(|_| WorkingCopyFailure::MissingOrChanged)?;
    if header.as_slice() != crop_header(binding) {
        return Err(WorkingCopyFailure::MissingOrChanged);
    }
    let mut hash = Sha256::new();
    hash.update(header);
    let mut contents = file.take(count * 4 + 1);
    let mut chunk = [0; HASH_BUFFER_BYTES];
    loop {
        let read = contents
            .read(&mut chunk)
            .map_err(|_| WorkingCopyFailure::MissingOrChanged)?;
        if read == 0 {
            break;
        }
        let data = chunk
            .get(..read)
            .ok_or(WorkingCopyFailure::MissingOrChanged)?;
        hash.update(data);
        if let Some(output) = &mut pixels {
            output.extend_from_slice(data);
        }
    }
    if contents.limit() != 1 || ImageHash::new(hash.finalize().into()) != digest {
        return Err(WorkingCopyFailure::MissingOrChanged);
    }
    Ok(())
}

/// Restores only the integrity-checked private crop, preserving its original binding and time.
///
/// # Errors
/// Refuses missing, changed or unconfirmed evidence; never reopens the original screenshot.
pub fn restore_manual_attachment(
    report: &Report,
    store: &mut impl WorkingCopyStore,
) -> Result<AttachmentPreview, WorkingCopyFailure> {
    let attachment = report
        .attachment()
        .ok_or(WorkingCopyFailure::MissingOrChanged)?;
    Ok(AttachmentPreview {
        binding: attachment.binding(),
        time: attachment.time(),
        raster: store.load(report)?,
    })
}
