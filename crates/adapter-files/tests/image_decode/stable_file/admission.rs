// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pre-decode admission and partially written colour metadata.

use std::cell::Cell;
use std::time::Duration;
use std::{fs, io};

use tallyline_adapter_files::api::model::{FileIntake, FileRefusal, SetAsideReason};
use tallyline_shared_kernel::api::model::CaptureId;

use super::Fixture;
use super::common::{self, PngSpec};

const MAX_HEADER_BYTES: usize = 4 * 1024 * 1024;

#[test]
fn the_register_can_refuse_each_format_before_a_decode_is_accepted() -> io::Result<()> {
    for (name, bytes) in super::supported_images()? {
        let fixture = Fixture::create(&format!("register-{name}"), &bytes)?;
        let gate = super::waiting(fixture.gate()?, 0, 750)?;
        let result = super::poll(
            gate,
            || Duration::from_millis(750),
            |_| Err("register unavailable"),
        );
        assert!(matches!(result, Err("register unavailable")), "{name}");
    }
    Ok(())
}

#[test]
fn a_truncated_pixel_payload_still_needs_registration_and_then_retries() -> io::Result<()> {
    let [(_, mut bmp), ..] = super::supported_images()?;
    bmp.truncate(54);
    let fixture = Fixture::create("bmp-header", &bmp)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let result = super::poll(
        gate,
        || Duration::from_millis(750),
        |_| Err("record failed"),
    );
    assert!(matches!(result, Err("record failed")));
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let mut registered = false;
    let result = super::poll(
        gate,
        || Duration::from_millis(750),
        |_| {
            registered = true;
            Ok::<_, ()>(())
        },
    );
    assert!(registered);
    assert!(matches!(result, Ok(FileIntake::Waiting { .. })));
    Ok(())
}

#[test]
fn incomplete_colour_chunks_are_retryable_while_the_body_is_missing() -> io::Result<()> {
    let mut header = PngSpec::rgb8(&common::source().rgb).encode();
    header.truncate(33);
    header.extend_from_slice(&4u32.to_be_bytes());
    for kind in [b"iCCP", b"gAMA"] {
        let bytes = [header.as_slice(), kind, b"\x01"].concat();
        let fixture = Fixture::create("partial-colour", &bytes)?;
        let gate = super::waiting(fixture.gate()?, 0, 750)?;
        let _retry = super::waiting(gate, 750, 850)?;
    }
    Ok(())
}

#[test]
fn a_partial_bmp_calibration_waits_for_the_rest_of_the_header() -> io::Result<()> {
    let mut bmp = vec![0; 74];
    bmp[..2].copy_from_slice(b"BM");
    bmp[14..18].copy_from_slice(&108u32.to_le_bytes());
    let fixture = Fixture::create("bmp-calibration", &bmp)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let _retry = super::waiting(gate, 750, 850)?;
    Ok(())
}

#[test]
fn jpeg_fill_and_standalone_markers_count_toward_the_header_limit() -> io::Result<()> {
    for marker in [[0xff, 0xff], [0xff, 0x01]] {
        let mut bytes = vec![0xff, 0xd8];
        bytes.extend(marker.into_iter().cycle().take(MAX_HEADER_BYTES));
        assert_header_too_large("large-jpeg", &bytes)?;
    }
    Ok(())
}

#[test]
fn a_file_rewritten_during_registration_needs_a_new_quiet_period() -> io::Result<()> {
    let png = PngSpec::rgb8(&common::source().rgb).encode();
    let fixture = Fixture::create("changed", &png)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let elapsed = Cell::new(Duration::from_millis(750));
    let result = super::poll(
        gate,
        || elapsed.get(),
        |_| {
            elapsed.set(Duration::from_millis(1550));
            fs::write(&fixture.path, b"GIF89a")
        },
    )?;
    let FileIntake::Waiting { gate, retry_at } = result else {
        panic!("rewritten file was accepted");
    };
    assert_eq!(retry_at, Duration::from_millis(2300));
    let result = super::poll(
        gate,
        || Duration::from_millis(2300),
        |_| Err("foreign format"),
    );
    assert!(matches!(
        result,
        Ok(FileIntake::SetAside(FileRefusal {
            reason: SetAsideReason::UnsupportedFormat,
            ..
        }))
    ));
    Ok(())
}

#[test]
fn the_digest_describes_the_exact_encoded_bytes() -> io::Result<()> {
    let bmp = [
        0x42, 0x4d, 0x3a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x36, 0x00, 0x00, 0x00, 0x28,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x18, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0a, 0x14, 0x1e, 0x00,
    ];
    let expected = CaptureId::from_sha256([
        0xa2, 0x4f, 0x66, 0xba, 0x18, 0x53, 0x13, 0xcc, 0xdf, 0xed, 0xd7, 0xe7, 0xbf, 0x7e, 0x24,
        0xa7, 0x69, 0xb9, 0xef, 0x19, 0xb0, 0xd9, 0xca, 0x99, 0xe7, 0xee, 0x05, 0xe7, 0x3f, 0xe0,
        0xe4, 0x14,
    ]);
    let fixture = Fixture::create("known-digest", &bmp)?;
    let modified = fs::metadata(&fixture.path)?.modified()?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let result = super::poll(gate, || Duration::from_millis(750), |_| Ok::<_, ()>(()));
    let Ok(FileIntake::Checked {
        file, time: None, ..
    }) = result
    else {
        panic!("one-pixel BMP failed");
    };
    assert_eq!(file.id, expected);
    assert_eq!(file.size, 58);
    assert_eq!(file.modified, modified);
    Ok(())
}

#[test]
fn the_registration_itself_can_exhaust_the_budget() -> io::Result<()> {
    let png = PngSpec::rgb8(&common::source().rgb).encode();
    let fixture = Fixture::create("slow-register", &png)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let elapsed = Cell::new(Duration::from_millis(29_990));
    let result = super::poll(
        gate,
        || elapsed.get(),
        |_| {
            elapsed.set(Duration::from_secs(30));
            Ok::<_, ()>(())
        },
    );
    assert_eq!(elapsed.get(), Duration::from_secs(30));
    assert!(matches!(result, Ok(FileIntake::TimedOut)));
    Ok(())
}

fn assert_header_too_large(label: &str, bytes: &[u8]) -> io::Result<()> {
    let fixture = Fixture::create(label, bytes)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let result = super::poll(
        gate,
        || Duration::from_millis(750),
        |_| Err("oversized header registered"),
    );
    assert!(matches!(
        result,
        Ok(FileIntake::SetAside(FileRefusal {
            reason: SetAsideReason::HeaderTooLarge,
            ..
        }))
    ));
    Ok(())
}

#[test]
fn the_declared_colour_chunk_must_fit_even_if_the_body_is_missing() -> io::Result<()> {
    const SIGNATURE_AND_IHDR: usize = 33;
    const CHUNK_OVERHEAD: usize = 12;
    let padding = MAX_HEADER_BYTES - SIGNATURE_AND_IHDR - CHUNK_OVERHEAD - 8;
    let mut bytes = PngSpec::rgb8(&common::source().rgb)
        .chunk(b"tEXt", &vec![b'a'; padding])
        .encode();
    bytes.truncate(MAX_HEADER_BYTES - 8);
    bytes.extend_from_slice(b"\0\0\0\x04gAMA");
    assert_header_too_large("partial-gamma", &bytes)
}

#[test]
fn the_first_scan_header_counts_toward_the_jpeg_limit() -> io::Result<()> {
    let [_, _, (_, bytes)] = super::supported_images()?;
    let sos = bytes
        .windows(2)
        .position(|w| w == [0xff, 0xda])
        .expect("first scan");
    let mut padded = bytes[..2].to_vec();
    padded.resize(MAX_HEADER_BYTES - sos, 0xff);
    padded.extend_from_slice(&bytes[2..]);
    assert_header_too_large("jpeg-scan", &padded)
}

#[test]
fn overlimit_jpeg_dimensions_are_terminal_before_the_scan_header_arrives() -> io::Result<()> {
    for marker in [0xc0, 0xc1, 0xc2] {
        let header = [
            0xff, 0xd8, 0xff, marker, 0x00, 0x11, 0x08, 0x20, 0x00, 0x40, 0x00,
        ];
        let fixture = Fixture::create("oversized-sof", &header)?;
        let gate = super::waiting(fixture.gate()?, 0, 750)?;
        let result = super::poll(
            gate,
            || Duration::from_millis(750),
            |_| Err("oversized frame registered"),
        );
        assert!(matches!(
            result,
            Ok(FileIntake::SetAside(FileRefusal {
                reason: SetAsideReason::TooManyPixels,
                ..
            }))
        ));
    }
    Ok(())
}
