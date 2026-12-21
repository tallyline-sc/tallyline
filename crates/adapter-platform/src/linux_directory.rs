// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Descriptor-based access to local Linux data directories.

use rustix::fs::{Mode, OFlags};
use std::fs::File;
use std::path::{Component, Path};

const EXT: u32 = 0xef53;
const XFS: u32 = 0x5846_5342;
const BTRFS: u32 = 0x9123_683e;
const TMPFS: u32 = 0x0102_1994;
const OVERLAYFS: u32 = 0x794c_7630;

pub(crate) fn open_unlinked(path: &Path) -> Option<File> {
    let mut components = path.components();
    if components.next()? != Component::RootDir {
        return None;
    }
    let mut directory = File::open("/").ok()?;
    for component in components {
        let Component::Normal(name) = component else {
            return None;
        };
        let next = rustix::fs::openat(
            &directory,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
        directory = File::from(next);
    }
    Some(directory)
}

pub(crate) fn known_filesystem(directory: &File) -> bool {
    rustix::fs::fstatfs(directory)
        .ok()
        .and_then(|filesystem| u32::try_from(filesystem.f_type).ok())
        .is_some_and(|kind| matches!(kind, EXT | XFS | BTRFS | TMPFS | OVERLAYFS))
}
