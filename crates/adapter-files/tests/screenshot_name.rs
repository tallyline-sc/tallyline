// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Calendar evidence from exact screenshot basenames.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

use tallyline_adapter_files::api;
use tallyline_shared_kernel::api::model::CivilTime;

#[test]
fn r_cap_5_q_policy__star_citizen_names_preserve_the_local_second_and_ignore_the_suffix() {
    for name in [
        "ScreenShot-2026-11-02_17-14-50-3A2.jpg",
        "ScreenShot-2026-11-02_17-14-50-000.jpg",
        "ScreenShot-2026-11-02_17-14-50-FFF.jpg",
    ] {
        assert_eq!(
            api::screenshot_local_time(name),
            CivilTime::new(2026, 11, 2, 17, 14, 50),
            "{name}"
        );
    }
}

#[test]
fn r_cap_5_q_policy__only_the_exact_basename_and_a_real_calendar_second_supply_a_local_time() {
    for name in [
        "ScreenShot-2026-02-29_17-14-50-3A2.jpg",
        "ScreenShot-2100-02-29_17-14-50-3A2.jpg",
        "ScreenShot-2026-04-31_17-14-50-3A2.jpg",
        "ScreenShot-2026-11-02_24-14-50-3A2.jpg",
        "ScreenShot-2026-11-02_17-14-60-3A2.jpg",
        "ScreenShot-2026-11-02_17-14-50-3a2.jpg",
        "ScreenShot-2026-11-02_17-14-50-3G2.jpg",
        "ScreenShot-2026-11-+2_17-14-50-3A2.jpg",
        "ScreenShot-2026-11-02_17-14-50-3\u{00DF}.jpg",
        "folder/ScreenShot-2026-11-02_17-14-50-3A2.jpg",
        "ScreenShot-2026-11-02_17-14-50-3A2.png",
        "ScreenShot-2026-11-02_17-14-50-3A2.jpg.bak",
        "2026-11-02 17-14-50.png",
    ] {
        assert_eq!(api::screenshot_local_time(name), None, "{name}");
    }
}
