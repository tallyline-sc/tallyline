// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Content identity across independent screenshot observations.

use std::cell::Cell;
use std::fs::{self, File};
use std::io;
use std::time::Duration;

use tallyline_adapter_files::api::FileRegister;
use tallyline_adapter_files::api::model::{
    FileFingerprint, FileIntake, FileReservation, FileStatus,
};

use super::Fixture;
use super::register::{Interruption, Register};

fn inspect(
    fixture: &Fixture,
    register: &mut impl FileRegister<Error = io::Error>,
) -> io::Result<FileIntake> {
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    gate.poll(|| Duration::from_millis(750), register)
}

#[test]
fn copied_bytes_skip_registration_even_after_the_timestamp_changes() -> io::Result<()> {
    for (name, bytes) in super::supported_images()? {
        let original = Fixture::create(&format!("original-{name}"), &bytes)?;
        let mut register = Register::default();
        let FileIntake::Checked {
            file: first,
            time: None,
            ..
        } = inspect(&original, &mut register)?
        else {
            panic!("expected an initial decode");
        };
        register.accept(first);
        let copy = Fixture::create(&format!("copy-{name}"), &bytes)?;
        File::options()
            .write(true)
            .open(&copy.path)?
            .set_modified(first.modified - Duration::from_secs(60))?;
        let FileIntake::Skipped {
            file,
            status: FileStatus::Imported,
        } = inspect(&copy, &mut register)?
        else {
            panic!("expected a duplicate {name}");
        };
        assert_eq!(file.id, first.id);
        assert_ne!(file.modified, first.modified);
        assert_eq!(register.reservations, 1);
    }
    Ok(())
}

#[test]
fn a_racing_import_waits_until_its_owner_settles() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Fixture::create("competing", &bytes)?;
    let mut register = Register {
        interruption: Interruption::ConcurrentReservation,
        ..Register::default()
    };
    let FileIntake::Waiting { gate, retry_at } = inspect(&fixture, &mut register)? else {
        panic!("a competing reservation must not discard this candidate");
    };
    assert_eq!(retry_at, Duration::from_millis(850));
    let FileIntake::Waiting { gate, retry_at } = gate.poll(|| retry_at, &mut register)? else {
        panic!("the active reservation must still prevent admission");
    };
    assert_eq!(retry_at, Duration::from_millis(1050));
    let Some(id) = register.last else {
        panic!("lost the concurrent reservation");
    };
    assert_eq!(
        register.entries.insert(id, FileStatus::Imported),
        Some(FileStatus::Decoding)
    );
    let result = gate.poll(|| retry_at, &mut register)?;
    assert!(matches!(
        result,
        FileIntake::Skipped {
            status: FileStatus::Imported,
            ..
        }
    ));
    assert_eq!(register.reservations, 1);
    Ok(())
}

#[test]
fn retrying_a_partial_payload_is_not_blocked_by_its_own_reservation() -> io::Result<()> {
    let [(_, mut bmp), ..] = super::supported_images()?;
    bmp.truncate(54);
    let fixture = Fixture::create("partial-reservation", &bmp)?;
    let mut register = Register::default();
    let FileIntake::Waiting { gate, retry_at } = inspect(&fixture, &mut register)? else {
        panic!("expected a retry for an incomplete bitmap");
    };
    assert!(register.entries.is_empty());
    let result = gate.poll(|| retry_at, &mut register)?;
    assert!(matches!(result, FileIntake::Waiting { .. }));
    assert_eq!(register.reservations, 2);
    assert!(register.entries.is_empty());
    Ok(())
}

#[test]
fn a_failed_file_is_recognised_before_reparsing_its_header_after_a_rename() -> io::Result<()> {
    let mut fixture = Fixture::create("failed", b"GIF89a")?;
    let mut register = Register::default();
    let FileIntake::SetAside(refusal) = inspect(&fixture, &mut register)? else {
        panic!("expected unsupported content");
    };
    let Some(file) = refusal.fingerprint else {
        panic!("missing fingerprint");
    };
    assert_eq!(register.lookup(file.id)?, Some(FileStatus::Failed));
    let renamed = fixture.path.with_extension("renamed");
    fs::rename(&fixture.path, &renamed)?;
    fixture.path = renamed;
    let result = inspect(&fixture, &mut register)?;
    assert!(
        matches!(result, FileIntake::Skipped { file: current, status: FileStatus::Failed } if current.id == file.id)
    );
    assert_eq!(register.reservations, 0);
    Ok(())
}

#[test]
fn changed_bytes_with_identical_metadata_are_new_content() -> io::Result<()> {
    let [(_, mut bmp), ..] = super::supported_images()?;
    let fixture = Fixture::create("same-stamp", &bmp)?;
    let mut register = Register::default();
    let FileIntake::Checked {
        file: first,
        time: None,
        ..
    } = inspect(&fixture, &mut register)?
    else {
        panic!("expected a bitmap");
    };
    register.accept(first);
    let original = bmp.clone();
    let pixel = bmp
        .last_mut()
        .ok_or_else(|| io::Error::other("missing bitmap payload"))?;
    *pixel ^= 0xff;
    fs::write(&fixture.path, &bmp)?;
    File::options()
        .write(true)
        .open(&fixture.path)?
        .set_modified(first.modified)?;
    let FileIntake::Checked {
        file: second,
        time: None,
        ..
    } = inspect(&fixture, &mut register)?
    else {
        panic!("matching metadata hid a different image");
    };
    assert_eq!(first.modified, second.modified);
    assert_eq!(first.size, second.size);
    assert_ne!(first.id, second.id);
    register.accept(second);
    fs::write(&fixture.path, &original)?;
    let result = inspect(&fixture, &mut register)?;
    assert!(
        matches!(result, FileIntake::Skipped { file, status: FileStatus::Imported } if file.id == first.id)
    );
    assert_eq!(register.reservations, 2);
    Ok(())
}

#[test]
fn a_competing_worker_does_not_make_a_stable_file_unstable_at_the_deadline() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Fixture::create("competing-deadline", &bytes)?;
    let mut register = Register {
        interruption: Interruption::ConcurrentReservation,
        ..Register::default()
    };
    let FileIntake::Waiting { gate, .. } = inspect(&fixture, &mut register)? else {
        panic!("the other worker is still decoding");
    };
    let result = gate.poll(|| Duration::from_secs(30), &mut register)?;
    assert!(matches!(result, FileIntake::TimedOut));
    assert_eq!(
        register.entries.values().copied().collect::<Vec<_>>(),
        [FileStatus::Decoding]
    );
    Ok(())
}

#[test]
fn an_expired_retry_cannot_overwrite_a_competing_entry() -> io::Result<()> {
    let [(_, mut bmp), ..] = super::supported_images()?;
    bmp.truncate(54);
    let fixture = Fixture::create("competing-retry", &bmp)?;
    for status in [
        FileStatus::Decoding,
        FileStatus::Imported,
        FileStatus::Failed,
        FileStatus::Changed,
    ] {
        let mut register = Register::default();
        let FileIntake::Waiting { gate, .. } = inspect(&fixture, &mut register)? else {
            panic!("expected an incomplete image");
        };
        let Some(id) = register.last else {
            panic!("the truncated payload needed a reservation");
        };
        register.entries.insert(id, status);
        let result = gate.poll(|| Duration::from_secs(30), &mut register)?;
        match status {
            FileStatus::Decoding => assert!(matches!(result, FileIntake::TimedOut)),
            FileStatus::Imported | FileStatus::Failed | FileStatus::Changed => assert!(
                matches!(result, FileIntake::Skipped { status: actual, .. } if status == actual)
            ),
        }
        assert_eq!(register.lookup(id)?, Some(status));
    }
    Ok(())
}

#[test]
fn lookup_failure_does_not_acquire_a_reservation() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Fixture::create("lookup-error", &bytes)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let mut register = Register::unavailable();
    let result = gate.poll(|| Duration::from_millis(750), &mut register);
    assert!(matches!(result, Err(error) if error.to_string() == "lookup failed"));
    assert!(register.held.is_none());
    assert_eq!(register.releases, 0);
    assert_eq!(register.reservations, 0);
    Ok(())
}

#[test]
fn replacement_during_registration_releases_the_original_reservation() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Fixture::create("release-changed", &bytes)?;
    let gate = super::waiting(fixture.gate()?, 0, 750)?;
    let replace = || fs::write(&fixture.path, b"GIF89a");
    let mut register = Register {
        on_reserve: Some(&replace),
        ..Register::default()
    };
    let result = gate.poll(|| Duration::from_millis(750), &mut register)?;
    assert!(matches!(result, FileIntake::Waiting { .. }));
    assert!(register.held.is_none());
    assert_eq!(register.releases, 1);
    Ok(())
}

#[test]
fn a_reservation_crossing_the_deadline_must_be_released_or_report_an_error() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Fixture::create("slow-release", &bytes)?;
    for interruption in [Interruption::None, Interruption::ReleaseError] {
        let gate = super::waiting(fixture.gate()?, 0, 750)?;
        let elapsed = Cell::new(Duration::from_millis(750));
        let delay = || {
            elapsed.set(Duration::from_secs(30));
            Ok(())
        };
        let mut register = Register {
            interruption,
            on_reserve: Some(&delay),
            ..Register::default()
        };
        let result = gate.poll(|| elapsed.get(), &mut register);
        if interruption == Interruption::ReleaseError {
            assert!(matches!(result, Err(error) if error.to_string() == "release failed"));
        } else {
            assert!(matches!(result, Ok(FileIntake::TimedOut)));
            assert!(register.held.is_none());
        }
        assert_eq!(register.releases, 1);
    }
    Ok(())
}

#[test]
fn a_race_while_recording_a_header_refusal_waits_for_the_other_worker() -> io::Result<()> {
    let fixture = Fixture::create("competing-header", b"GIF89a")?;
    let mut register = Register {
        interruption: Interruption::ConcurrentRefusal,
        ..Register::default()
    };
    let FileIntake::Waiting { gate, retry_at } = inspect(&fixture, &mut register)? else {
        panic!("a failed header check must respect an active reservation");
    };
    assert_eq!(retry_at, Duration::from_millis(850));
    register.interruption = Interruption::None;
    register.entries.clear();
    let result = gate.poll(|| retry_at, &mut register)?;
    assert!(matches!(result, FileIntake::SetAside(_)));
    assert_eq!(register.reservations, 0);
    assert_eq!(register.releases, 0);
    Ok(())
}

#[test]
fn an_expired_retry_cannot_replace_a_newer_reservation_by_the_same_worker() -> io::Result<()> {
    let [(_, mut bmp), ..] = super::supported_images()?;
    bmp.truncate(54);
    let fixture = Fixture::create("reused-worker", &bmp)?;
    let mut register = Register::default();
    let FileIntake::Waiting { gate, .. } = inspect(&fixture, &mut register)? else {
        panic!("expected an incomplete image");
    };
    let Some(id) = register.last else {
        panic!("missing attempt");
    };
    let metadata = fs::metadata(&fixture.path)?;
    let file = FileFingerprint {
        id,
        size: metadata.len(),
        modified: metadata.modified()?,
    };
    assert_eq!(register.reserve(file)?, FileReservation::Acquired);
    let result = gate.poll(|| Duration::from_secs(30), &mut register)?;
    assert!(matches!(result, FileIntake::TimedOut));
    assert_eq!(register.held, Some(id));
    assert_eq!(register.lookup(id)?, Some(FileStatus::Decoding));
    assert_eq!(register.releases, 1);
    Ok(())
}

#[test]
fn a_failure_that_cannot_be_recorded_is_a_register_error() -> io::Result<()> {
    let fixture = Fixture::create("record-error", b"GIF89a")?;
    let mut register = Register {
        interruption: Interruption::RecordError,
        ..Register::default()
    };
    let result = inspect(&fixture, &mut register);
    assert!(matches!(result, Err(error) if error.to_string() == "failure record unavailable"));
    assert!(register.entries.is_empty());
    assert_eq!(register.reservations, 0);
    Ok(())
}

#[test]
fn a_file_completed_during_the_last_wait_does_not_get_a_stale_failure() -> io::Result<()> {
    let fixture = Fixture::create("completed-at-deadline", b"\xff\xd8")?;
    let mut register = Register::default();
    let FileIntake::Waiting { gate, .. } = inspect(&fixture, &mut register)? else {
        panic!("incomplete header")
    };
    let [(_, bytes), ..] = super::supported_images()?;
    fs::write(&fixture.path, bytes)?;
    let result = gate.poll(|| Duration::from_secs(30), &mut register)?;
    assert!(matches!(result, FileIntake::Unstable));
    assert!(register.entries.is_empty());
    assert!(matches!(
        inspect(&fixture, &mut register)?,
        FileIntake::Checked { .. }
    ));
    Ok(())
}
