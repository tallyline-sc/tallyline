// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Section continuity and per-card assignments in a single report group.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::scroll_coverage::{
    OrderedCaptures, ScrollCoverage, ScrollError, ScrollPage, sort_pages,
};
use crate::scroll_thumb::ScrollThumb;
use crate::shop_header::{Expansion, Section};
use crate::shop_sections::{CardHeading, ShopReading, SideDecision};
use tallyline_shared_kernel::api::model::{CaptureId, TradeSide};

/// Origin of the section assigned to a complete card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionAssignment {
    /// A header appears above this card.
    Local(Section),
    /// An earlier capture shows a continuing open section.
    Inherited(Section),
    /// A closed, disputed or unsupported section excludes the card.
    Excluded(Section),
    /// No reliable header applies.
    Unknown,
}

impl SectionAssignment {
    /// Returns the section only when the assignment supports a report row.
    #[must_use]
    pub const fn row_section(self) -> Option<Section> {
        match self {
            Self::Local(section) | Self::Inherited(section) => Some(section),
            Self::Unknown | Self::Excluded(_) => None,
        }
    }
}

/// Geometric and section evidence independent of the reference catalogue.
#[derive(Debug)]
pub struct SectionCoverage {
    order: OrderedCaptures,
    assignments: BTreeMap<(CaptureId, usize), SectionAssignment>,
    complete: bool,
}

impl SectionCoverage {
    /// Returns the assignment for an original complete card, if present.
    #[must_use]
    pub fn assignment(&self, capture: CaptureId, index: usize) -> Option<SectionAssignment> {
        self.assignments.get(&(capture, index)).copied()
    }

    /// Returns capture order and geometric gaps.
    #[must_use]
    pub const fn order(&self) -> &OrderedCaptures {
        &self.order
    }

    /// Reports whether all required sections were visible, expanded and gap-free.
    #[must_use]
    pub const fn full_coverage(&self) -> bool {
        self.complete
    }
}

/// Assigns complete cards in one pre-grouped shop list to sections.
///
/// The caller must resolve ambiguous sides before grouping captures.
///
/// # Errors
/// Refuses empty groups and repeated captures.
pub fn stitch_sections(
    side: TradeSide,
    mut pages: Vec<(ScrollPage, &ShopReading)>,
) -> Result<SectionCoverage, ScrollError> {
    sort_pages(&mut pages, |(page, _)| *page)?;
    let order = OrderedCaptures::from_sorted(pages.iter().map(|(page, _)| *page).collect());
    let mut result = SectionCoverage {
        complete: order.coverage() == &ScrollCoverage::Complete && all_expanded(side, &pages),
        order,
        assignments: BTreeMap::new(),
    };
    let mut joins = SectionJoins::default();
    let mut open = SectionAssignment::Unknown;
    let mut remaining = pages.into_iter().peekable();
    while let Some((page, shop)) = remaining.next() {
        let next = remaining.peek().and_then(|(next, _)| next.thumb());
        let join = joins.advance(page.thumb(), shop.last_header.as_ref(), next);
        if join != Join::Continuous {
            open = SectionAssignment::Unknown;
        }
        let compatible = compatible(side, shop);
        result.complete &= compatible && !shop.contested && !join.disputed();
        result.assign(page.capture(), shop, compatible, open);
        open = if compatible && join != Join::Disputed {
            open_after(shop, open)
        } else {
            SectionAssignment::Unknown
        };
    }
    Ok(result)
}

impl SectionCoverage {
    fn assign(
        &mut self,
        capture: CaptureId,
        shop: &ShopReading,
        compatible: bool,
        open: SectionAssignment,
    ) {
        for (index, heading) in shop.headings() {
            let assignment = match heading {
                _ if !compatible => SectionAssignment::Unknown,
                CardHeading::Contested => SectionAssignment::Unknown,
                CardHeading::Leading => open,
                CardHeading::Local(header) if header.supported() => {
                    SectionAssignment::Local(header.section)
                }
                CardHeading::Local(header) => SectionAssignment::Excluded(header.section),
            };
            self.complete &= assignment != SectionAssignment::Unknown;
            self.assignments.insert((capture, index), assignment);
        }
    }
}

fn open_after(shop: &ShopReading, incoming: SectionAssignment) -> SectionAssignment {
    match shop.headers().last() {
        None => incoming,
        Some(last) if shop.contested_bottom || last.expansion != Expansion::Expanded => {
            SectionAssignment::Unknown
        }
        Some(last) if last.supported() => SectionAssignment::Inherited(last.section),
        Some(last) => SectionAssignment::Excluded(last.section),
    }
}

fn compatible(side: TradeSide, shop: &ShopReading) -> bool {
    match shop.side() {
        SideDecision::Ambiguous => true,
        SideDecision::Inconsistent => false,
        SideDecision::Resolved(found) => found == side,
    }
}

fn all_expanded(side: TradeSide, pages: &[(ScrollPage, &ShopReading)]) -> bool {
    let required: &[Section] = match side {
        TradeSide::Buy => &[Section::InStock, Section::OutOfStock],
        TradeSide::Sell => &[Section::SellableCargo, Section::InDemand, Section::NoDemand],
    };
    let headers = || pages.iter().flat_map(|(_, shop)| shop.headers());
    headers()
        .all(|header| required.contains(&header.section) && header.expansion == Expansion::Expanded)
        && required
            .iter()
            .all(|section| headers().any(|header| header.section == *section))
}

#[derive(PartialEq, Eq)]
enum Join {
    Separate,
    Continuous,
    Disputed,
    FreshHeading,
}

impl Join {
    fn disputed(&self) -> bool {
        matches!(self, Self::Disputed | Self::FreshHeading)
    }
}

/// Carries the furthest conflicting extent across shorter intermediate pages.
#[derive(Default)]
struct SectionJoins {
    previous: Option<(ScrollThumb, Option<f64>)>,
    disputed_until: Option<ScrollThumb>,
}

impl SectionJoins {
    fn dispute(&mut self, position: ScrollThumb) {
        if self
            .disputed_until
            .is_none_or(|edge| position.extends(edge))
        {
            self.disputed_until = Some(position);
        }
    }

    fn advance(
        &mut self,
        thumb: Option<ScrollThumb>,
        last_header: Option<&Range<f64>>,
        next: Option<ScrollThumb>,
    ) -> Join {
        let previous = self.previous;
        self.previous = thumb.map(|position| (position, last_header.map(|span| span.end)));
        let Some(position) = thumb else {
            return Join::Separate;
        };
        let tied = |other: ScrollThumb| position.by_start(other).is_eq();
        if let Some((left, end)) = previous
            && !left.ends_before(position)
            && (!position.extends(left)
                || end.is_some_and(|fraction| !left.clears(position, fraction)))
        {
            self.dispute(left);
        }
        if next.is_some_and(tied) || previous.is_some_and(|(left, _)| tied(left)) {
            self.dispute(position);
        }
        if let Some(edge) = self.disputed_until
            && !edge.ends_before(position)
        {
            return if last_header.is_some_and(|span| position.beyond(edge, span.start)) {
                Join::FreshHeading
            } else {
                Join::Disputed
            };
        }
        if previous.is_some_and(|(left, _)| !left.ends_before(position)) {
            Join::Continuous
        } else {
            Join::Separate
        }
    }
}
