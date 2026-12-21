// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Intake scheduling for an already opened screenshot.

mod admission;
mod batch;
mod duplicates;
mod folder;
mod import;
mod register;

use std::env;
use std::fs::{self, File};
use std::io::{self, Cursor, Write};
use std::path::PathBuf;
use std::process;
use std::time::{Duration, SystemTime};

use image::{DynamicImage, ImageFormat, RgbImage};
use jpeg_encoder::SamplingFactor;
use tallyline_adapter_files::api::model::{
    FileFingerprint, FileIntake, FileRefusal, FileReservation, FileStatus, HdrContainer,
    ImageIntakeSettings, SetAsideReason, StableFileSettings,
};
use tallyline_adapter_files::api::{FileRegister, StableFileGate};
use tallyline_shared_kernel::api::model::CaptureId;

use super::common::{self, PngSpec};

struct Admission<F>(F);

impl<E, F: FnMut(FileFingerprint) -> Result<(), E>> FileRegister for Admission<F> {
    type Error = E;

    fn lookup(&mut self, _: CaptureId) -> Result<Option<FileStatus>, E> {
        Ok(None)
    }

    fn reserve(&mut self, file: FileFingerprint) -> Result<FileReservation, E> {
        (self.0)(file)?;
        Ok(FileReservation::Acquired)
    }

    fn fail_reserved(&mut self, _: FileFingerprint, _: &SetAsideReason) -> Result<(), E> {
        Ok(())
    }

    fn record_if_vacant(
        &mut self,
        _: FileFingerprint,
        _: &SetAsideReason,
    ) -> Result<Option<FileStatus>, E> {
        Ok(None)
    }

    fn release(&mut self, _: FileFingerprint) -> Result<(), E> {
        Ok(())
    }
}

fn poll<E>(
    gate: StableFileGate,
    clock: impl Fn() -> Duration,
    admit: impl FnMut(FileFingerprint) -> Result<(), E>,
) -> Result<FileIntake, E> {
    gate.poll(clock, &mut Admission(admit))
}

struct Fixture {
    path: PathBuf,
}

impl Fixture {
    fn create(label: &str, bytes: &[u8]) -> io::Result<Self> {
        let path = env::temp_dir().join(format!("tallyline-stable-{}-{label}", process::id()));
        let mut writer = File::create_new(&path)?;
        let fixture = Self { path };
        writer.write_all(bytes)?;
        Ok(fixture)
    }

    fn gate(&self) -> io::Result<StableFileGate> {
        Ok(StableFileGate::new(
            File::open(&self.path)?,
            StableFileSettings::default(),
        ))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        assert!(
            fs::remove_file(&self.path).is_ok(),
            "remove the synthetic screenshot"
        );
    }
}

fn waiting(gate: StableFileGate, elapsed_ms: u64, next_ms: u64) -> io::Result<StableFileGate> {
    let result = poll(
        gate,
        || Duration::from_millis(elapsed_ms),
        |_| Err("early registration"),
    );
    let Ok(FileIntake::Waiting { gate, retry_at }) = result else {
        return Err(io::Error::other(format!(
            "expected to wait at {elapsed_ms} ms"
        )));
    };
    assert_eq!(retry_at, Duration::from_millis(next_ms));
    Ok(gate)
}

#[test]
fn the_quiet_period_ends_at_750_ms_and_returns_the_registered_identity() -> io::Result<()> {
    let bytes = PngSpec::rgb8(&common::source().rgb).encode();
    let fixture = Fixture::create("quiet", &bytes)?;
    let gate = waiting(fixture.gate()?, 0, 750)?;
    let gate = waiting(gate, 749, 750)?;
    let mut recorded = None;
    let result = poll(
        gate,
        || Duration::from_millis(750),
        |fingerprint| {
            recorded = Some(fingerprint);
            Ok::<_, ()>(())
        },
    );
    let Ok(FileIntake::Checked {
        file, time: None, ..
    }) = result
    else {
        panic!("the PNG should pass its check decode");
    };
    assert_eq!(recorded, Some(file));
    Ok(())
}

#[test]
fn unsupported_formats_are_set_aside_before_registration() -> io::Result<()> {
    for (name, bytes, expected) in [
        (
            "foreign",
            b"GIF89a".as_slice(),
            SetAsideReason::UnsupportedFormat,
        ),
        (
            "wrong-type",
            b"\0\0\0\x18ftx",
            SetAsideReason::UnsupportedFormat,
        ),
        (
            "too-short",
            b"\0\0\0\x0cfty",
            SetAsideReason::UnsupportedFormat,
        ),
        (
            "too-large",
            b"\xff\xff\xff\xfffty",
            SetAsideReason::UnsupportedFormat,
        ),
        (
            "hdr",
            b"II\xbc\x01".as_slice(),
            SetAsideReason::HdrFormat(HdrContainer::JpegXr),
        ),
    ] {
        let fixture = Fixture::create(name, bytes)?;
        let gate = waiting(fixture.gate()?, 0, 750)?;
        let result = poll(
            gate,
            || Duration::from_millis(750),
            |_| Err("unexpected decode"),
        );
        let Ok(FileIntake::SetAside(FileRefusal {
            reason,
            fingerprint: Some(file),
        })) = result
        else {
            panic!("unsupported input must finish without registration");
        };
        assert_eq!(reason, expected);
        assert_eq!(file.size, fs::metadata(&fixture.path)?.len());
        assert_eq!(file.modified, fs::metadata(&fixture.path)?.modified()?);
    }
    Ok(())
}

fn supported_images() -> io::Result<[(&'static str, Vec<u8>); 3]> {
    let source = common::source();
    let mut bmp = Vec::new();
    let png = PngSpec::rgb8(&source.rgb).encode();
    let jpeg = common::jpeg(&source.rgb, SamplingFactor::R_4_4_4, false, None);
    let rgb = RgbImage::from_raw(source.width, source.height, source.rgb)
        .ok_or_else(|| io::Error::other("invalid sample dimensions"))?;
    DynamicImage::ImageRgb8(rgb)
        .write_to(&mut Cursor::new(&mut bmp), ImageFormat::Bmp)
        .map_err(io::Error::other)?;
    Ok([("bmp", bmp), ("png", png), ("jpeg", jpeg)])
}

#[test]
fn oversized_dimensions_are_refused_before_any_register_write() -> io::Result<()> {
    for (name, bytes) in supported_images()? {
        let limits = ImageIntakeSettings::new(1_000_000, 100, 1024, 100).expect("small budget");
        let settings =
            StableFileSettings::new(Duration::from_millis(100), limits).expect("quiet setting");
        let fixture = Fixture::create(name, &bytes)?;
        let gate = StableFileGate::new(File::open(&fixture.path)?, settings);
        let gate = waiting(gate, 0, 100)?;
        let result = poll(
            gate,
            || Duration::from_millis(100),
            |_| Err("oversized image registered"),
        );
        assert!(
            matches!(
                result,
                Ok(FileIntake::SetAside(FileRefusal {
                    reason: SetAsideReason::TooManyPixels,
                    ..
                }))
            ),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn an_incomplete_signature_retries_with_backoff_and_can_finish() -> io::Result<()> {
    let png = PngSpec::rgb8(&common::source().rgb).encode();
    let fixture = Fixture::create("partial", b"\x89PN")?;
    let gate = waiting(fixture.gate()?, 0, 750)?;
    let gate = waiting(gate, 750, 850)?;
    let gate = waiting(gate, 849, 850)?;
    let gate = waiting(gate, 850, 1050)?;
    let gate = waiting(gate, 1050, 1450)?;
    fs::write(&fixture.path, png)?;
    let gate = waiting(gate, 1450, 2200)?;
    let gate = waiting(gate, 2199, 2200)?;
    let result = poll(gate, || Duration::from_millis(2200), |_| Ok::<_, ()>(()));
    assert!(matches!(result, Ok(FileIntake::Checked { .. })));
    Ok(())
}

#[test]
fn the_deadline_applies_to_backoff_and_files_that_keep_changing() -> io::Result<()> {
    let fixture = Fixture::create("deadline", b"\xff\xd8")?;
    let gate = waiting(fixture.gate()?, 0, 750)?;
    let gate = waiting(gate, 29_950, 30_000)?;
    let result = poll(gate, || Duration::from_secs(30), |_| Err("past deadline"));
    assert!(matches!(
        result,
        Ok(FileIntake::SetAside(FileRefusal {
            reason: SetAsideReason::DecodeFailed(_),
            ..
        }))
    ));

    let gate = waiting(fixture.gate()?, 0, 750)?;
    fs::write(&fixture.path, b"\xff\xd8\xff")?;
    let gate = waiting(gate, 29_999, 30_000)?;
    let result = poll(gate, || Duration::from_secs(30), |_| Err("past deadline"));
    assert!(matches!(result, Ok(FileIntake::Unstable)));
    Ok(())
}

#[test]
fn modification_alone_restarts_the_quiet_period_and_elapsed_time_never_rewinds() -> io::Result<()> {
    let fixture = Fixture::create("modified", b"GIF89a")?;
    let gate = waiting(fixture.gate()?, 0, 750)?;
    let file = File::options().write(true).open(&fixture.path)?;
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000))?;
    drop(file);
    let gate = waiting(gate, 749, 1499)?;
    let gate = waiting(gate, 1498, 1499)?;
    let result = poll(
        gate,
        || Duration::from_millis(1497),
        |_| Err("clock regressed"),
    );
    assert!(matches!(result, Ok(FileIntake::ClockRegressed)));
    Ok(())
}

#[test]
fn settings_leave_time_for_a_stable_observation() {
    let limits = ImageIntakeSettings::default();
    for invalid in [Duration::ZERO, Duration::from_secs(30), Duration::MAX] {
        assert!(StableFileSettings::new(invalid, limits).is_err());
    }
    assert!(StableFileSettings::new(Duration::from_millis(29_999), limits).is_ok());
}

#[test]
fn rechecks_back_off_to_two_seconds_without_losing_the_terminal_reason() -> io::Result<()> {
    let fixture = Fixture::create("backoff", b"B")?;
    let mut gate = waiting(fixture.gate()?, 0, 750)?;
    for (at, next) in [
        (750, 850),
        (850, 1050),
        (1050, 1450),
        (1450, 2250),
        (2250, 3850),
        (3850, 5850),
        (5850, 7850),
    ] {
        gate = waiting(gate, at, next)?;
    }
    let result = poll(gate, || Duration::from_secs(31), |_| Err("late decode"));
    assert!(matches!(
        result,
        Ok(FileIntake::SetAside(FileRefusal {
            reason: SetAsideReason::DecodeFailed(_),
            ..
        }))
    ));
    Ok(())
}

#[test]
fn an_unfinished_brand_waits_only_until_the_container_is_known() -> io::Result<()> {
    for (name, complete, expected) in [
        ("avif", b"\0\0\0\x18ftypavif".as_slice(), HdrContainer::Avif),
        (
            "heif",
            b"\0\0\0\x18ftypmif1\0\0\0\0heic",
            HdrContainer::Heif,
        ),
    ] {
        for length in 1..complete.len() {
            let (partial, _) = complete.split_at(length);
            let fixture = Fixture::create(name, partial)?;
            let gate = waiting(fixture.gate()?, 0, 750)?;
            let gate = waiting(gate, 750, 850)?;
            fs::write(&fixture.path, complete)?;
            let gate = waiting(gate, 850, 1600)?;
            let result = poll(
                gate,
                || Duration::from_millis(1600),
                |_| Err("foreign format"),
            );
            assert!(
                matches!(result, Ok(FileIntake::SetAside(FileRefusal { reason: SetAsideReason::HdrFormat(actual), .. })) if actual == expected)
            );
        }
    }
    Ok(())
}

#[test]
fn the_file_and_profile_limits_apply_before_registration() -> io::Result<()> {
    let source = common::source();
    let png = PngSpec::rgb8(&source.rgb)
        .chunk(b"iCCP", b"name\0\0unread")
        .encode();
    for (size, profile, expected) in [
        (32, 1024, SetAsideReason::FileTooLarge),
        (1_000_000, 8, SetAsideReason::ProfileTooLarge),
    ] {
        let limits = ImageIntakeSettings::new(size, 10_000, profile, 10_000).expect("small budget");
        let settings =
            StableFileSettings::new(Duration::from_millis(750), limits).expect("quiet setting");
        let fixture = Fixture::create("file-profile", &png)?;
        let gate = StableFileGate::new(File::open(&fixture.path)?, settings);
        let gate = waiting(gate, 0, 750)?;
        let result = poll(
            gate,
            || Duration::from_millis(750),
            |_| Err("oversized image registered"),
        );
        let Ok(FileIntake::SetAside(actual)) = result else {
            panic!("expected a terminal limit refusal");
        };
        assert_eq!(actual.reason, expected);
        assert_eq!(
            actual.fingerprint.is_some(),
            expected == SetAsideReason::ProfileTooLarge
        );
    }
    Ok(())
}

#[test]
fn changing_only_the_size_restarts_the_quiet_period() -> io::Result<()> {
    let fixture = Fixture::create("resized", b"GIF")?;
    let modified = fs::metadata(&fixture.path)?.modified()?;
    let gate = waiting(fixture.gate()?, 0, 750)?;
    let mut writer = File::options().append(true).open(&fixture.path)?;
    writer.write_all(b"89a")?;
    writer.set_modified(modified)?;
    drop(writer);
    assert_eq!(fs::metadata(&fixture.path)?.modified()?, modified);
    let gate = waiting(gate, 750, 1500)?;
    let result = poll(
        gate,
        || Duration::from_millis(1500),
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

#[cfg(target_os = "linux")]
#[test]
fn an_open_directory_is_not_a_retryable_file() -> io::Result<()> {
    let dir = File::open(env::temp_dir())?;
    let gate = StableFileGate::new(dir, StableFileSettings::default());
    let result = poll(gate, || Duration::ZERO, |_| Err("directory registered"));
    assert!(matches!(result, Ok(FileIntake::NotRegular)));
    Ok(())
}

#[test]
fn an_overlimit_file_has_no_synthetic_identity_even_after_a_retry() -> io::Result<()> {
    let limits = ImageIntakeSettings::new(4, 100, 8, 100).expect("small budget");
    let settings =
        StableFileSettings::new(Duration::from_millis(750), limits).expect("quiet setting");
    let fixture = Fixture::create("changed-limit", b"B")?;
    let gate = StableFileGate::new(File::open(&fixture.path)?, settings);
    let gate = waiting(gate, 0, 750)?;
    let gate = waiting(gate, 750, 850)?;
    fs::write(&fixture.path, b"GIF89a")?;
    let gate = waiting(gate, 850, 1600)?;
    let result = poll(
        gate,
        || Duration::from_millis(1600),
        |_| Err("oversized file"),
    );
    assert!(matches!(
        result,
        Ok(FileIntake::SetAside(FileRefusal {
            reason: SetAsideReason::FileTooLarge,
            fingerprint: None,
        }))
    ));
    Ok(())
}
