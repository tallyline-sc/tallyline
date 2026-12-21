// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capacity before the first private directory and on each subsequent write.

use super::{PanelCopies, PanelCopyFailure, PanelCopyStore, evidence};
use std::cell::Cell;
use tallyline_workflows::api::model::{PanelReserve, PanelSpace};

#[test]
fn the_reserve_applies_to_remaining_bytes_without_overflow() {
    for (reserve, bytes) in
        PanelReserve::ALL
            .into_iter()
            .zip([67_108_864, 134_217_728, 268_435_456, 536_870_912])
    {
        assert_eq!(reserve.bytes(), bytes);
        for (free, size, expected) in [
            (None, 0, PanelSpace::Unknown),
            (Some(bytes), 0, PanelSpace::Ready),
            (Some(bytes - 1), 0, PanelSpace::Low),
            (Some(bytes + 1), 1, PanelSpace::Ready),
            (Some(bytes), 1, PanelSpace::Low),
            (Some(u64::MAX), u64::MAX, PanelSpace::Low),
            (Some(0), u64::MAX, PanelSpace::Low),
        ] {
            assert_eq!(PanelSpace::for_write(free, bytes, size), expected);
        }
    }
}

#[test]
fn an_unknown_or_short_parent_does_not_create_the_directory() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path().join("panels");
    let reserve = 1_024;
    for (available, failure) in [
        (None, PanelCopyFailure::SpaceUnknown { write_bytes: 0 }),
        (
            Some(reserve - 1),
            PanelCopyFailure::LowSpace { write_bytes: 0 },
        ),
    ] {
        let result = PanelCopies::new(path.clone(), reserve, |directory| {
            assert_eq!(directory, root.path());
            available
        });
        assert_eq!(result.err(), Some(failure));
        assert!(!path.try_exists().expect("directory status"));
    }
}

#[test]
fn a_parent_measurement_cannot_substitute_for_the_target_probe() {
    let root = tempfile::tempdir().expect("private directory");
    let path = root.path().join("panels");
    let reserve = 1_024;
    let parent_checked = Cell::new(false);
    let mut store = PanelCopies::new(path.clone(), reserve, |directory| {
        if directory == root.path() {
            assert!(!path.try_exists().expect("directory status"));
            parent_checked.set(true);
            return Some(reserve);
        }
        assert!(parent_checked.get());
        assert_eq!(directory, path);
        None
    })
    .expect("space in parent");
    let draft = evidence().expect("draft evidence");
    assert!(matches!(
        store.save_pair(draft.pages().first().expect("draft page")),
        Err(PanelCopyFailure::SpaceUnknown { write_bytes }) if write_bytes > 0
    ));
    assert_eq!(path.read_dir().expect("private directory").count(), 0);
}

#[test]
fn an_unrelated_file_appearing_during_the_probe_survives_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("panels");
    let draft = evidence()?;
    let page = draft.pages().first().ok_or("missing page")?;
    let mut store = PanelCopies::new(path.clone(), 0, |_| Some(u64::MAX)).expect("create store");
    let digest = store.save_pair(page).expect("reference pair");
    let target = path.read_dir()?.next().ok_or("missing pair")??.path();
    let pair = std::fs::read(&target)?;
    for identical in [false, true] {
        std::fs::remove_file(&target)?;
        let other = if identical {
            pair.as_slice()
        } else {
            b"independent writer"
        };
        let mut racing = PanelCopies::new(path.clone(), 0, |_| {
            std::fs::write(&target, other).expect("competing file");
            Some(u64::MAX)
        })
        .expect("open store");
        let result = racing.save_pair(page);
        assert!(std::fs::read(&target)? == other, "competing file replaced");
        assert_eq!(
            result,
            if identical {
                Ok(digest)
            } else {
                Err(PanelCopyFailure::MissingOrChanged)
            }
        );
        assert_eq!(path.read_dir()?.count(), 1);
    }
    Ok(())
}

#[test]
fn checking_the_reserve_never_creates_a_directory_or_follows_an_invalid_target()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_adapter_files::api::ocr_panel_space;

    let root = tempfile::tempdir()?;
    let data = root.path();
    let panels = data.join("panels");
    let reserve = PanelReserve::Mib128;
    let check = || {
        ocr_panel_space(data, reserve, 0, |directory| {
            if directory == data {
                Some(reserve.bytes())
            } else {
                assert_eq!(directory, panels);
                Some(reserve.bytes() - 1)
            }
        })
    };
    assert_eq!(check(), PanelSpace::Ready);
    assert!(!panels.try_exists()?);
    std::fs::write(&panels, b"unrelated file")?;
    assert_eq!(check(), PanelSpace::Unknown);
    assert_eq!(std::fs::read(&panels)?, b"unrelated file");
    std::fs::remove_file(&panels)?;
    PanelCopies::new(panels.clone(), reserve.bytes(), |_| Some(reserve.bytes()))
        .expect("private panel directory");
    assert_eq!(check(), PanelSpace::Low);
    assert_eq!(panels.read_dir()?.count(), 0);
    Ok(())
}

#[test]
fn retry_requires_the_blocked_pair_length_even_when_the_reserve_alone_fits() {
    use tallyline_adapter_files::api::ocr_panel_space;

    let root = tempfile::tempdir().unwrap();
    let data = root.path();
    let draft = evidence().unwrap();
    let reserve = PanelReserve::Mib64;
    let mut store = PanelCopies::new(data.join("panels"), reserve.bytes(), |_| {
        Some(reserve.bytes())
    })
    .unwrap();
    let Err(PanelCopyFailure::LowSpace { write_bytes }) = store.save_pair(&draft.pages()[0]) else {
        panic!("blocked pair length required");
    };
    assert!(write_bytes > 0);
    let required = reserve.bytes() + write_bytes;
    for (free, expected) in [
        (None, PanelSpace::Unknown),
        (Some(required - 1), PanelSpace::Low),
        (Some(required), PanelSpace::Ready),
    ] {
        assert_eq!(
            ocr_panel_space(data, reserve, write_bytes, |_| free),
            expected
        );
    }
    assert_eq!(data.join("panels").read_dir().unwrap().count(), 0);
}
