// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Approved image decode colour and format regression fixtures.

#[path = "support/directory.rs"]
mod directory;

mod image_decode {
    mod bmp_and_containers;
    mod common;
    mod jpeg;
    mod png;
    mod stable_file;
}
