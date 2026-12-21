// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Name evidence and heading positions in the masked shop.

use crate::card_layout::{CaptureLayout, CardBorder};
use crate::commodity_name::{CommodityResolver, NameDecision, NameEvidence};
use crate::layout_refusal::LayoutRefusal;
use crate::numeric_profile::{Band, NumericProfile};
use crate::shop_header::{Expansion, Section};
use crate::shop_regions::{ShopField, ShopRegion};
use crate::text_line;

const MAX_LINES: usize = 2;

#[derive(Clone, Default)]
pub(crate) struct NameBlock {
    lines: Vec<NameLine>,
    crossing: bool,
    bytes: usize,
    line_count: usize,
}

#[derive(Clone)]
struct NameLine {
    region: ShopRegion,
    text: String,
    band: Option<Band>,
}

impl NameBlock {
    fn push(&mut self, text: &str, region: ShopRegion, band: Option<Band>) {
        self.bytes += text.len() + usize::from(!self.lines.is_empty());
        self.line_count += text.lines().filter(|line| !line.trim().is_empty()).count();
        let text = if self.over_budget() {
            String::new()
        } else {
            text.to_owned()
        };
        self.lines.push(NameLine { region, text, band });
    }

    pub(crate) fn readable(&self) -> bool {
        !self.crossing
            && !self.over_budget()
            && self
                .lines
                .iter()
                .any(|line| line.band == Some(Band::Quantity))
    }

    fn over_budget(&self) -> bool {
        self.bytes > text_line::MAX_BYTES || self.line_count > MAX_LINES
    }

    pub(crate) fn resolve(mut self, resolver: &CommodityResolver<'_>) -> ShopField<NameDecision> {
        self.lines.sort_by(|a, b| a.top().total_cmp(&b.top()));
        let value = if self.over_budget() {
            NameDecision::LimitExceeded
        } else if self.crossing {
            NameDecision::Unmatched
        } else {
            match self.lines.as_slice() {
                [line] if line.band == Some(Band::Quantity) => {
                    if self.line_count == 1 {
                        resolver.detected_line(&line.text)
                    } else {
                        resolver.resolve(NameEvidence::Continuation(&line.text))
                    }
                }
                [head, tail] if head.band == Some(Band::Quantity) && head.bottom() < tail.top() => {
                    let block = format!("{}\n{}", head.text, tail.text);
                    resolver.resolve(NameEvidence::Continuation(&block))
                }
                _ => NameDecision::Unmatched,
            }
        };
        ShopField {
            value,
            regions: self.lines.into_iter().map(|line| line.region).collect(),
        }
    }
}

impl NameLine {
    fn top(&self) -> f64 {
        let [a, b, _, _] = self.region.corners();
        a[1].min(b[1])
    }

    fn bottom(&self) -> f64 {
        let [_, _, c, d] = self.region.corners();
        c[1].max(d[1])
    }
}

pub(crate) struct NamePass<'a> {
    profile: NumericProfile,
    pub(crate) disputed_footer: bool,
    names: &'a mut [NameBlock],
}

impl<'a> NamePass<'a> {
    pub(crate) fn new(profile: NumericProfile, names: &'a mut [NameBlock]) -> Self {
        Self {
            profile,
            disputed_footer: false,
            names,
        }
    }

    pub(crate) fn observe(
        &mut self,
        layout: &CaptureLayout,
        text: &str,
        corners: [[f64; 2]; 4],
    ) -> Result<(), LayoutRefusal> {
        let dimensions = layout.dimensions;
        if text.trim().is_empty() || self.profile.in_number_column(dimensions, corners) {
            return Ok(());
        }
        let width = f64::from(dimensions[0]);
        let heading = Section::at_inset(corners, width)
            && (Section::recognise(Expansion::split(text).0).is_some()
                || text.trim_matches(' ').eq_ignore_ascii_case("IN"));
        let complete = layout
            .separated_cards()?
            .iter()
            .map(|card| (card.index, [card.top, card.bottom], true));
        let partial = layout
            .partial
            .iter()
            .map(|&(index, edges)| (index, edges, false));
        for (index, edges, full) in complete.chain(partial) {
            if heading
                && !full
                && layout.viewport.fraction(edges[1].at(0.5)) >= 1.
                && corners.iter().any(|&[x, y]| y >= edges[0].at(x / width))
            {
                self.disputed_footer = true;
                self.names
                    .get_mut(index)
                    .ok_or(LayoutRefusal::Card)?
                    .crossing = true;
                continue;
            }
            if !self.profile.touches_fields(edges, width, corners) {
                continue;
            }
            let band = self.profile.row_band(edges, dimensions, corners);
            if band != Some(Band::Quantity) && inventory_status(text) {
                continue;
            }
            let block = self.names.get_mut(index).ok_or(LayoutRefusal::Card)?;
            let [a, b, c, d] = corners;
            let extent = a[1].min(b[1])..c[1].max(d[1]);
            let [top, bottom] = edges;
            let inside = if full {
                corners
                    .iter()
                    .all(|&[x, y]| top.at(x / width) < y && y < bottom.at(x / width))
            } else {
                matches!(top, CardBorder::Detected(_)) && layout.viewport.clears_name(edges, extent)
            };
            if inside {
                block.push(text, ShopRegion::from_observation(corners), band);
            } else {
                block.crossing = true;
            }
        }
        Ok(())
    }
}

fn inventory_status(text: &str) -> bool {
    [
        "OUT OF STOCK",
        "VERY LOW INVENTORY",
        "LOW INVENTORY",
        "MEDIUM INVENTORY",
        "HIGH INVENTORY",
        "VERY HIGH INVENTORY",
        "MAX INVENTORY",
    ]
    .iter()
    .any(|label| text_line::matches_label(text, label))
}
