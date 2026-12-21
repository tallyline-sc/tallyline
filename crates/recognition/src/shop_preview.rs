// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unconfirmed values from one locally corrected shop panel.

use crate::card_layout::{CardLayout, CompleteCard};
use crate::cargo_boxes;
use crate::commodity_name::{CommodityResolver, NameDecision};
use crate::commodity_rows::{CandidateBudget, Scan};
use crate::numeric_fields::CardNumbers;
use crate::numeric_pass::NumericPass;
use crate::numeric_profile::NumericProfile;
use crate::numeric_reading::DecimalPrices;
use crate::panel_geometry::PreparedPanels;
use crate::reading_issue::ReadingIssue;
use crate::scroll_coverage::ScrollPage;
use crate::scroll_thumb::ScrollThumb;
use crate::scroll_track;
use crate::shop_cargo::{Reading, Strip};
use crate::shop_names::{NameBlock, NamePass};
use crate::shop_regions::ShopField;
use crate::shop_sections::{CardHeading, ShopDetector, ShopReading, SideDecision};
use std::sync::Arc;
use tallyline_game::api::model::CaptureInstant;
use tallyline_reference_data::api::model::{NameSettings, ReferenceSnapshot};
use tallyline_shared_kernel::api::model::{
    CaptureId, ContainerSize, PricePerScu, ScuQuantity, TradeSide,
};

/// Suggestions for one complete card in screen order.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopPreviewRow {
    /// Trade side suggested by the shop evidence, if resolved.
    pub side: Option<TradeSide>,
    /// Catalogue decision for the name block without the reader text.
    pub commodity: ShopField<NameDecision>,
    /// Literal unit price without an ambiguous currency repair.
    pub price: ShopField<Result<PricePerScu, ReadingIssue>>,
    /// Literal amount with its full leading group.
    pub quantity: ShopField<Result<ScuQuantity, ReadingIssue>>,
    /// Contiguous literal sizes corroborated by the card's box outlines.
    pub sizes: ShopField<Option<Vec<ContainerSize>>>,
}

/// Reads complete cards under locally supported headings without approving any field.
/// A refused layout, inconsistent side or failed detector yields no preview.
#[must_use]
pub fn preview_shop(
    panels: &PreparedPanels<impl Copy>,
    snapshot: &ReferenceSnapshot,
    detector: &mut dyn ShopDetector,
) -> Option<Vec<ShopPreviewRow>> {
    Some(read_shop_preview(panels, snapshot, detector)?.into_local_rows())
}

/// One masked shop preview with position evidence from the same corrected panel.
#[derive(Debug)]
pub struct ShopPreview {
    rows: Vec<ShopPreviewRow>,
    indices: Vec<usize>,
    leading: usize,
    first_leading: Option<usize>,
    shop: Option<Box<ShopReading>>,
    names: Vec<NameDecision>,
    thumb: Option<ScrollThumb>,
    capture: Option<(CaptureId, Arc<PreparedPanels>)>,
}

impl From<Vec<ShopPreviewRow>> for ShopPreview {
    /// Supplied local rows have no evidence for cross-image assignments.
    fn from(rows: Vec<ShopPreviewRow>) -> Self {
        Self {
            rows,
            indices: Vec::new(),
            leading: 0,
            first_leading: None,
            shop: None,
            names: Vec::new(),
            thumb: None,
            capture: None,
        }
    }
}

impl ShopPreview {
    /// Reads an identified queue capture while retaining both masked inputs.
    #[must_use]
    pub fn read_capture(
        id: CaptureId,
        panels: Arc<PreparedPanels>,
        snapshot: &ReferenceSnapshot,
        detector: &mut dyn ShopDetector,
    ) -> Option<Self> {
        let mut preview = read_shop_preview(&panels, snapshot, detector)?;
        preview.capture = Some((id, panels));
        Some(preview)
    }

    /// Returns the original queue identity and masked pair only for a captured reading.
    #[must_use]
    pub fn capture(&self) -> Option<(CaptureId, &Arc<PreparedPanels>)> {
        self.capture.as_ref().map(|(id, panels)| (*id, panels))
    }

    /// Allows supplied rows or a reading made from the requested queue image.
    #[must_use]
    pub fn matches_capture(&self, id: CaptureId) -> bool {
        self.capture
            .as_ref()
            .is_none_or(|(source, _)| *source == id)
    }

    /// Resolves the trade side from the shop reading or unanimous supplied rows.
    #[must_use]
    pub fn side(&self) -> Option<TradeSide> {
        match self.reading().map(|shop| shop.side()) {
            Some(SideDecision::Resolved(side)) => Some(side),
            Some(SideDecision::Ambiguous | SideDecision::Inconsistent) => None,
            None => {
                let side = self.rows.first()?.side?;
                self.rows
                    .iter()
                    .all(|row| row.side == Some(side))
                    .then_some(side)
            }
        }
    }

    /// Returns eligible cards in screen order, including the unassigned leading block.
    #[must_use]
    pub fn candidates(&self) -> &[ShopPreviewRow] {
        &self.rows
    }

    /// Looks up a contributing card by its original layout index before ordering or filtering.
    #[must_use]
    pub fn candidate_at(&self, card_index: usize) -> Option<&ShopPreviewRow> {
        let row = self.indices.iter().position(|&index| index == card_index)?;
        self.rows.get(row)
    }

    /// Returns the original layout index of each eligible row in screen order.
    #[must_use]
    pub fn indices(&self) -> &[usize] {
        &self.indices
    }

    /// Returns every global decision, including names outside the field preview.
    pub(crate) fn original_names(&self) -> &[NameDecision] {
        &self.names
    }

    /// Counts all bounded spelling choices, including those outside visible rows.
    #[must_use]
    pub fn ambiguous_names(&self) -> usize {
        let bounded =
            |name: &&NameDecision| matches!(name, NameDecision::Ambiguous(ids) if !ids.is_empty());
        if self.reading().is_some() {
            self.names.iter().filter(bounded).count()
        } else {
            self.rows
                .iter()
                .map(|row| &row.commodity.value)
                .filter(bounded)
                .count()
        }
    }

    /// Returns only cards supported by a heading in this image.
    #[must_use]
    pub fn local_rows(&self) -> &[ShopPreviewRow] {
        self.rows.split_at(self.leading).1
    }

    /// Discards unassigned cards and releases the section evidence.
    #[must_use]
    pub fn into_local_rows(mut self) -> Vec<ShopPreviewRow> {
        self.rows.drain(..self.leading);
        self.rows
    }

    /// Returns the original card index of the first preview row without a local heading.
    #[must_use]
    pub const fn first_leading(&self) -> Option<usize> {
        self.first_leading
    }

    /// Returns the section evidence seen by the same reader pass.
    #[must_use]
    pub fn reading(&self) -> Option<&ShopReading> {
        self.shop.as_deref()
    }

    /// Binds every original candidate to the queue image, including hidden and partial cards.
    #[must_use]
    pub fn scan(&self, id: CaptureId, time: CaptureInstant) -> Option<Scan<'_>> {
        if !self.matches_capture(id) {
            return None;
        }
        let page = ScrollPage::new(id, time, self.thumb);
        Scan::new(page, self.reading()?, &self.names).ok()
    }

    /// Returns the measured interval only when the rail and thumb were distinguishable.
    #[must_use]
    pub const fn thumb(&self) -> Option<ScrollThumb> {
        self.thumb
    }
}

/// Reads the card fields and scroll position together without approving any field.
/// A refused layout, inconsistent side or failed detector yields no preview.
#[must_use]
pub fn read_shop_preview(
    panels: &PreparedPanels<impl Copy>,
    snapshot: &ReferenceSnapshot,
    detector: &mut dyn ShopDetector,
) -> Option<ShopPreview> {
    let layout = panels.discover_shop_layout().ok()?;
    let complete = layout.separated_cards().ok()?;
    if layout.cards().is_empty() {
        return Some(Vec::new().into());
    }
    let mut names = vec![NameBlock::default(); layout.cards().len()];
    // The preview uses relative card bands and whole prices.
    let profile = NumericProfile::new(0.60, 0.26, 0.52, DecimalPrices::WholeOnly)?;
    let pass = NamePass::new(profile, &mut names);
    let mut heights = Vec::new();
    let numbers =
        NumericPass::new(profile, complete).measuring(panels.shop().raster(), &mut heights);
    let strips = Strip::prepare(&layout, panels).ok()?;
    let mut shop = layout
        .read_lines(panels, detector, strips, Some(numbers), Some(pass))
        .ok()?;
    let mut preview = ShopPreview::from(Vec::new());
    let width = f64::from(panels.shop().raster().width());
    let resolver = CommodityResolver::new(snapshot, NameSettings::default());
    let mut inputs = CardInputs {
        names,
        heights,
        width,
        resolver,
    };
    inputs.collect(&mut shop, complete, &mut preview)?;
    preview.thumb = scroll_track::measure(panels.shop());
    preview.shop = Some(Box::new(shop));
    Some(preview)
}

struct CardInputs<'a> {
    names: Vec<NameBlock>,
    heights: Vec<Option<u32>>,
    width: f64,
    resolver: CommodityResolver<'a>,
}

impl CardInputs<'_> {
    fn collect(
        &mut self,
        shop: &mut ShopReading,
        complete: &[CompleteCard],
        preview: &mut ShopPreview,
    ) -> Option<()> {
        let side = match shop.side() {
            SideDecision::Resolved(side) => Some(side),
            SideDecision::Ambiguous => None,
            SideDecision::Inconsistent => return None,
        };
        let mut budget = CandidateBudget::new();
        preview.names = vec![NameDecision::Unmatched; self.names.len()];
        for ((layout, block), decision) in shop
            .cards
            .iter_mut()
            .zip(&mut self.names)
            .zip(&mut preview.names)
        {
            if let CardLayout::PartialCard { name_for_gap } = layout
                && block.readable()
            {
                *name_for_gap = true;
                *decision = std::mem::take(block).resolve(&self.resolver).value;
                budget.admit(decision).ok()?;
            }
        }
        for ((card, (fields, cargo)), (index, heading)) in complete
            .iter()
            .zip(shop.preview_fields())
            .zip(shop.headings())
        {
            let name = std::mem::take(self.names.get_mut(index)?).resolve(&self.resolver);
            budget.admit(&name.value).ok()?;
            let decision = preview.names.get_mut(index)?;
            let pending = match heading {
                CardHeading::Leading => true,
                CardHeading::Local(header) if header.supported() => false,
                CardHeading::Local(_) | CardHeading::Contested => {
                    *decision = name.value;
                    continue;
                }
            };
            decision.clone_from(&name.value);
            let row = self.row(side, name, card, fields, cargo);
            if row.has_evidence() {
                if pending {
                    preview.leading += 1;
                    preview.first_leading.get_or_insert(index);
                }
                preview.indices.push(index);
                preview.rows.push(row);
            }
        }
        Some(())
    }

    fn row(
        &self,
        side: Option<TradeSide>,
        commodity: ShopField<NameDecision>,
        card: &CompleteCard,
        fields: &CardNumbers,
        cargo: &Reading,
    ) -> ShopPreviewRow {
        ShopPreviewRow {
            side,
            commodity,
            price: ShopField::numeric(fields.literal_price(), &fields.price, &self.heights),
            quantity: ShopField::numeric(
                fields.literal_quantity(),
                &fields.quantity,
                &self.heights,
            ),
            sizes: ShopField {
                value: cargo.preview_sizes().map(<[_]>::to_vec),
                regions: vec![cargo_boxes::strip_region(card, self.width)],
            },
        }
    }
}

impl ShopPreviewRow {
    fn has_evidence(&self) -> bool {
        !self.commodity.regions.is_empty()
            || !self.price.regions.is_empty()
            || !self.quantity.regions.is_empty()
            || self.sizes.value.is_some()
    }
}
