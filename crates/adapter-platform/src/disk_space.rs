// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Worker-only capacity checks for private local copies.

use std::path::Path;

/// Returns bytes available to this user in the worker's local directory, or none if unknown.
#[must_use]
pub fn available_local_bytes(directory: &Path) -> Option<u64> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        windows::available(directory)
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    {
        let handle = crate::linux_directory::open_unlinked(directory)?;
        if !crate::linux_directory::known_filesystem(&handle) {
            return None;
        }
        let stats = rustix::fs::fstatvfs(&handle).ok()?;
        if stats.f_frsize == 0 || stats.f_bavail > stats.f_bfree || stats.f_bfree > stats.f_blocks {
            return None;
        }
        stats.f_bavail.checked_mul(stats.f_frsize)
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"),
        all(target_os = "linux", target_arch = "x86_64", target_env = "gnu")
    )))]
    {
        let _ = directory;
        None
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod windows {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use std::path::{Component, Path, PathBuf, Prefix};
    use std::ptr;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, GetDiskFreeSpaceExW, GetDriveTypeW,
    };

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;
    const MAX_PATH_UNITS: usize = 32_767;

    /// Checks the drive before looking up directory entries.
    ///
    /// # Safety
    /// SAFETY: The four UTF-16 units form a live, NUL-terminated drive root throughout the call.
    fn local_drive(letter: u8) -> bool {
        let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
        #[expect(
            unsafe_code,
            reason = "The standard library lacks a drive type query and the root is NUL-terminated."
        )]
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        matches!(kind, DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK)
    }

    fn check_directory(path: &Path) -> Option<()> {
        let mut components = path.components();
        let Component::Prefix(prefix) = components.next()? else {
            return None;
        };
        let Prefix::Disk(letter) = prefix.kind() else {
            return None;
        };
        if components.next()? != Component::RootDir || !local_drive(letter) {
            return None;
        }
        let mut checked = PathBuf::from(prefix.as_os_str());
        checked.push(r"\");
        for component in components {
            let Component::Normal(name) = component else {
                return None;
            };
            let bytes = name.as_encoded_bytes();
            if bytes.contains(&b':') || matches!(bytes.last(), Some(b' ' | b'.')) {
                return None;
            }
            checked.push(name);
            let metadata = std::fs::symlink_metadata(&checked).ok()?;
            if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            {
                return None;
            }
        }
        Some(())
    }

    /// Measures the directory's remaining capacity for the calling user.
    ///
    /// # Safety
    /// SAFETY: The terminated path and unique u64 output stay live. Optional outputs are null.
    pub(super) fn available(directory: &Path) -> Option<u64> {
        let mut path: Vec<u16> = directory
            .as_os_str()
            .encode_wide()
            .take(MAX_PATH_UNITS)
            .collect();
        if path.len() == MAX_PATH_UNITS || path.contains(&0) {
            return None;
        }
        check_directory(directory)?;
        path.push(0);
        let mut available = 0_u64;
        #[expect(
            unsafe_code,
            reason = "The standard library lacks a quota query and the only output is a live u64."
        )]
        let success = unsafe {
            GetDiskFreeSpaceExW(
                path.as_ptr(),
                &raw mut available,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        (success != 0).then_some(available)
    }
}
