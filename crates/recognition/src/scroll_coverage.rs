// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Geometric ordering of supplied shop views from one report group.

use std::cmp::Ordering;

use crate::scroll_thumb::ScrollThumb;
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::CaptureId;

/// Position evidence from one capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollPage {
    capture: CaptureId,
    instant: CaptureInstant,
    thumb: Option<ScrollThumb>,
}

impl ScrollPage {
    /// Preserves the time evidence independently of the visible track interval.
    #[must_use]
    pub const fn new(
        capture: CaptureId,
        instant: CaptureInstant,
        thumb: Option<ScrollThumb>,
    ) -> Self {
        Self {
            capture,
            instant,
            thumb,
        }
    }

    fn display_order(&self, other: &Self) -> Ordering {
        let position = match (self.thumb, other.thumb) {
            (Some(left), Some(right)) => left.by_start(right),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        position
            .then_with(|| match (self.instant, other.instant) {
                (CaptureInstant::Certain(a), CaptureInstant::Certain(b)) => a.cmp(&b),
                (CaptureInstant::Certain(_), _) => Ordering::Less,
                (_, CaptureInstant::Certain(_)) => Ordering::Greater,
                _ => Ordering::Equal,
            })
            .then_with(|| self.capture.cmp(&other.capture))
    }

    /// Returns the original capture identity.
    #[must_use]
    pub const fn capture(self) -> CaptureId {
        self.capture
    }

    /// Returns the recording time and its certainty.
    #[must_use]
    pub const fn instant(self) -> CaptureInstant {
        self.instant
    }

    /// Returns the visible portion of the list if measured.
    #[must_use]
    pub const fn thumb(self) -> Option<ScrollThumb> {
        self.thumb
    }
}

/// Geometric coverage independent of section visibility and expected goods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScrollCoverage {
    /// The intervals cover both ends and every point between them.
    Complete,
    /// Sections of the scrollbar track that no supplied page covers.
    Gaps(Vec<ScrollGap>),
    /// At least one thumb was not measured.
    Unknown,
}

/// Uncovered range identified by the neighbouring captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollGap {
    /// The capture starts below the top of the track.
    Before(CaptureId),
    /// The second capture starts beyond the first one's covered extent.
    Between(CaptureId, CaptureId),
    /// The capture ends above the bottom of the track.
    After(CaptureId),
}

/// The supplied pages cannot describe a report group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollError {
    /// There is no capture to order.
    Empty,
    /// Two pages claim the same source identity.
    DuplicateCapture,
}

/// Captures in display order with their geometric evidence.
#[derive(Debug, PartialEq, Eq)]
pub struct OrderedCaptures {
    pages: Vec<ScrollPage>,
    coverage: ScrollCoverage,
}

impl OrderedCaptures {
    pub(crate) fn from_sorted(pages: Vec<ScrollPage>) -> Self {
        let coverage = track_coverage(&pages).unwrap_or(ScrollCoverage::Unknown);
        Self { pages, coverage }
    }

    /// Returns the original page evidence in display order.
    #[must_use]
    pub fn pages(&self) -> &[ScrollPage] {
        &self.pages
    }

    /// Returns only the geometric extent of the captured list.
    #[must_use]
    pub const fn coverage(&self) -> &ScrollCoverage {
        &self.coverage
    }
}

/// Orders the captures of one report group by their scrollbar positions.
///
/// # Errors
/// Refuses empty input and repeated capture identities.
pub fn order_captures(mut pages: Vec<ScrollPage>) -> Result<OrderedCaptures, ScrollError> {
    sort_pages(&mut pages, |page| *page)?;
    Ok(OrderedCaptures::from_sorted(pages))
}

pub(crate) fn sort_pages<T>(
    pages: &mut [T],
    evidence: impl Fn(&T) -> ScrollPage,
) -> Result<(), ScrollError> {
    if pages.is_empty() {
        return Err(ScrollError::Empty);
    }
    let mut seen = std::collections::HashSet::new();
    if pages
        .iter()
        .any(|page| !seen.insert(evidence(page).capture))
    {
        return Err(ScrollError::DuplicateCapture);
    }
    pages.sort_unstable_by(|a, b| evidence(a).display_order(&evidence(b)));
    Ok(())
}

fn track_coverage(pages: &[ScrollPage]) -> Option<ScrollCoverage> {
    let (first, rest) = pages.split_first()?;
    let mut gaps = Vec::new();
    let mut edge = (first.capture, first.thumb?);
    if !edge.1.at_start() {
        gaps.push(ScrollGap::Before(first.capture));
    }
    for page in rest {
        let thumb = page.thumb?;
        if edge.1.ends_before(thumb) {
            gaps.push(ScrollGap::Between(edge.0, page.capture));
        }
        if thumb.extends(edge.1) {
            edge = (page.capture, thumb);
        }
    }
    if !edge.1.at_end() {
        gaps.push(ScrollGap::After(edge.0));
    }
    Some(if gaps.is_empty() {
        ScrollCoverage::Complete
    } else {
        ScrollCoverage::Gaps(gaps)
    })
}
