// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded image decoding and colour conversion.

mod bmp_input;
mod box_rows;
mod colour;
mod format;
mod hdr_curve;
mod jpeg_input;
pub(crate) mod model;
mod png_input;

pub(crate) const MAX_HEADER_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_CODEC_BYTES: u64 = 1024 * 1024 * 1024;

use format::Format;
pub(crate) use format::incomplete_signature;
use model::{
    DecodedImage, ImageFormat, ImageIntake, ImageIntakeSettings, RawRaster, SetAsideReason,
};
use std::convert::Infallible;
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) enum IntakeError<E> {
    Rejected(SetAsideReason),
    Registration(E),
}

impl<E> From<SetAsideReason> for IntakeError<E> {
    fn from(reason: SetAsideReason) -> Self {
        Self::Rejected(reason)
    }
}

/// Reads image bytes into sRGB or sets them aside with a reason.
#[must_use]
pub fn read_image(bytes: &[u8], settings: &ImageIntakeSettings) -> ImageIntake {
    match decode(bytes, settings, || Ok::<_, Infallible>(())) {
        Ok((format, raw)) => into_image(format, raw),
        Err(IntakeError::Rejected(reason)) => ImageIntake::SetAside(reason),
        Err(IntakeError::Registration(never)) => match never {},
    }
}

pub(crate) fn decode<E>(
    bytes: &[u8],
    settings: &ImageIntakeSettings,
    before_pixels: impl FnOnce() -> Result<(), E>,
) -> Result<(ImageFormat, RawRaster), IntakeError<E>> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > settings.max_file_bytes {
        return Err(SetAsideReason::FileTooLarge.into());
    }
    match format::detect(bytes) {
        Format::Hdr(container) => Err(SetAsideReason::HdrFormat(container).into()),
        Format::Unknown => Err(SetAsideReason::UnsupportedFormat.into()),
        Format::Png => admit(
            ImageFormat::Png,
            png_input::prepare(bytes, settings)?,
            before_pixels,
        ),
        Format::Bmp => admit(
            ImageFormat::Bmp,
            bmp_input::prepare(bytes, settings)?,
            before_pixels,
        ),
        Format::Jpeg => admit(
            ImageFormat::Jpeg,
            jpeg_input::prepare(bytes, settings)?,
            before_pixels,
        ),
    }
}

fn admit<E>(
    format: ImageFormat,
    pixels: impl FnOnce() -> Result<RawRaster, SetAsideReason>,
    before_pixels: impl FnOnce() -> Result<(), E>,
) -> Result<(ImageFormat, RawRaster), IntakeError<E>> {
    before_pixels().map_err(IntakeError::Registration)?;
    Ok((format, pixels()?))
}

fn into_image(format: ImageFormat, raw: RawRaster) -> ImageIntake {
    let pixels = raw
        .rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[r, g, b]| u32::from_be_bytes([255, r, g, b]))
        .collect();
    match ImageRaster::new(raw.width, raw.height, pixels) {
        Ok(raster) => ImageIntake::Decoded(DecodedImage {
            raster,
            format,
            downscaled: raw.downscaled,
        }),
        Err(_) => ImageIntake::SetAside(SetAsideReason::DecodeFailed(
            "invalid raster dimensions".into(),
        )),
    }
}

/// Reads a file through the same bounded image intake as byte-based sources.
#[must_use]
pub fn read_image_file(path: &std::path::Path, settings: &ImageIntakeSettings) -> ImageIntake {
    use std::io::Read;
    let read = || -> Result<Vec<u8>, SetAsideReason> {
        let file =
            std::fs::File::open(path).map_err(|e| SetAsideReason::FileUnreadable(e.to_string()))?;
        let metadata = file
            .metadata()
            .map_err(|e| SetAsideReason::FileUnreadable(e.to_string()))?;
        if metadata.len() > settings.max_file_bytes {
            return Err(SetAsideReason::FileTooLarge);
        }
        let mut bytes = Vec::new();
        file.take(settings.max_file_bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| SetAsideReason::FileUnreadable(e.to_string()))?;
        if bytes.len() as u64 > settings.max_file_bytes {
            return Err(SetAsideReason::FileTooLarge);
        }
        Ok(bytes)
    };
    match read() {
        Ok(bytes) => read_image(&bytes, settings),
        Err(reason) => ImageIntake::SetAside(reason),
    }
}
mod png_header;
