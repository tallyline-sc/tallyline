// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! In-memory terminal comparison for the gallery.

use super::terminal;

use tallyline_ui::api::GroupReviewPanel;
use tallyline_workflows::api;

pub(super) fn example() -> Result<GroupReviewPanel, Box<dyn std::error::Error>> {
    let mut draft = terminal::draft()?;
    draft.add_commodity(terminal::HEPHAESTANITE)?;
    let group = terminal::group(&[1, 2]).map_err(|error| format!("{error:?}"))?;
    let snapshot = terminal::prices()?;
    let context =
        terminal::context(&draft, &group, &snapshot).map_err(|error| format!("{error:?}"))?;
    let pages = [
        terminal::observed(1, 50, 100, "OUT OF STOCK x", "Iron")
            .map_err(|error| format!("{error:?}"))?,
        terminal::observed(2, 0, 49, "IN STOCK x", "Gold").map_err(|error| format!("{error:?}"))?,
    ];
    let review = api::review_cargo(&context, &pages).map_err(|error| format!("{error:?}"))?;
    GroupReviewPanel::new(&review, &context).ok_or_else(|| "Group context mismatch".into())
}
