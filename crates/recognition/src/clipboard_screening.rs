// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! In-memory terminal screening for opted-in clipboard images.

use crate::anchor_labels::TextDetector;
use crate::anchor_search::{self, AnchorSettings};
use crate::profile_match;
use crate::shop_profile::TerminalProfile;
use crate::terminal_header;
use tallyline_shared_kernel::api::model::ImageRaster;

/// Returns the original opaque raster for one measured layout with a matching heading.
/// Invalid inputs, inconclusive evidence and detector failures return only `None`.
#[must_use]
pub fn screen_clipboard_image(
    source: ImageRaster,
    settings: AnchorSettings,
    detector: &mut dyn TextDetector,
    profiles: &[TerminalProfile],
) -> Option<ImageRaster> {
    anchor_search::check_dimensions([source.width(), source.height()]).ok()?;
    if source
        .argb()
        .iter()
        .any(|pixel| pixel.to_be_bytes()[0] != u8::MAX)
    {
        return None;
    }
    let choice =
        profile_match::match_terminal_profiles(&source, settings, detector, profiles).ok()?;
    let pair = choice.measured()?;
    if !terminal_header::over_inventory(pair.evidence()) {
        return None;
    }
    terminal_header::exclusion(pair.evidence(), pair.shop()?, pair.location()?).ok()?;
    Some(source)
}
