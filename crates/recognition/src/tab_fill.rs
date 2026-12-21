// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative tab evidence from eligible shop pixels above the visible list.

use crate::card_layout::ListViewport;
use crate::panel_geometry::{PreparedPanel, PreparedPanels};
use crate::tone_evidence;
use crate::tone_evidence::ToneRegion;
use tallyline_shared_kernel::api::model::TradeSide;

/// Ordered shop tab regions and minimum differences in eight-bit mean codes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabFills {
    buy: ToneRegion,
    sell: ToneRegion,
    luma_margin: u8,
    saturation_margin: u8,
}

impl TabFills {
    /// Requires two non-empty fills, Buy entirely left of Sell, and positive margins.
    #[must_use]
    pub fn new(
        buy: ToneRegion,
        sell: ToneRegion,
        luma_margin: u8,
        saturation_margin: u8,
    ) -> Option<Self> {
        if buy.is_empty()
            || sell.is_empty()
            || buy.columns.end > sell.columns.start
            || luma_margin == 0
            || saturation_margin == 0
        {
            return None;
        }
        Some(Self {
            buy,
            sell,
            luma_margin,
            saturation_margin,
        })
    }

    /// Returns the tab leading in both mean normalised luma and mean HSV saturation.
    /// Invalid geometry, flat levels or either fill without eligible pixels yield no evidence.
    #[must_use]
    pub fn compare(
        &self,
        panels: &PreparedPanels<impl Copy>,
        viewport: ListViewport,
    ) -> Option<TradeSide> {
        let shop = panels.shop();
        viewport.validate(shop.raster().height(), 0).ok()?;
        if f64::from(self.buy.rows.end.max(self.sell.rows.end)) > viewport.top() {
            return None;
        }
        let buy = TabFill::measure(shop, &self.buy)?;
        let sell = TabFill::measure(shop, &self.sell)?;
        if buy.leads(&sell, self.luma_margin, self.saturation_margin) {
            Some(TradeSide::Buy)
        } else if sell.leads(&buy, self.luma_margin, self.saturation_margin) {
            Some(TradeSide::Sell)
        } else {
            None
        }
    }
}

#[derive(Default)]
struct TabFill {
    count: u64,
    luma: u64,
    saturation: u64,
}

impl TabFill {
    fn measure(panel: &PreparedPanel, region: &ToneRegion) -> Option<Self> {
        let stretch = panel.tone()?.stretch()?;
        let indices = region.eligible_indices(panel)?;
        let mut fill = Self::default();
        for (_, index) in indices {
            let pixel = *panel.raster().argb().get(index)?;
            let (saturation, _) = tone_evidence::saturation_and_value(pixel);
            fill.count += 1;
            fill.luma += u64::from(stretch(pixel));
            fill.saturation += u64::from(saturation);
        }
        (fill.count > 0).then_some(fill)
    }

    fn leads(&self, other: &Self, luma_margin: u8, saturation_margin: u8) -> bool {
        let meets_margin = |sum: u64, baseline: u64, margin: u8| {
            sum * other.count >= (baseline + u64::from(margin) * other.count) * self.count
        };
        meets_margin(self.luma, other.luma, luma_margin)
            && meets_margin(self.saturation, other.saturation, saturation_margin)
    }
}
