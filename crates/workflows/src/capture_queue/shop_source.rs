// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queue evidence for comparing two unconfirmed shop previews.

use super::CaptureQueue;
use tallyline_capture::api::model::{
    CaptureTime, EnvironmentSource, FolderAssignment, FrozenAssignment, ImportedCapture,
};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_recognition::api::StitchingService;
use tallyline_recognition::api::model::{
    LocationHints, NameUncertainty, ScrollCoverage, SectionAssignment, ShopPreview, ShopPreviewRow,
    ShopTerminals,
};
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::ScanForGrouping;
use tallyline_shared_kernel::api::model::{
    CaptureId, CommodityId, TerminalId, TradeSide, UexEnvironment,
};

/// One local preview with an unambiguous grouping key and a certain capture time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopSource {
    scan: ScanForGrouping,
    number: usize,
    terminal: TerminalId,
    side: TradeSide,
    channel: GameEnvironment,
    environment: UexEnvironment,
    assignment_source: EnvironmentSource,
    time: CaptureTime,
}

impl CaptureQueue {
    /// Associates one ready image with its location and shop hints for comparison only.
    #[must_use]
    pub fn shop_source(
        &self,
        id: CaptureId,
        location: &LocationHints,
        rows: &[ShopPreviewRow],
    ) -> Option<ShopSource> {
        self.source_on_side(id, sole_terminal(location)?, common_side(rows)?)
    }

    /// Requires a resolved side even when the preview contains only partial cards.
    #[must_use]
    pub fn shop_preview_source(
        &self,
        id: CaptureId,
        location: &LocationHints,
        preview: &ShopPreview,
    ) -> Option<ShopSource> {
        if !preview.matches_capture(id) {
            return None;
        }
        self.source_on_side(id, sole_terminal(location)?, preview.side()?)
    }

    /// Accepts only an explicit selection from the checked terminal list for this destination.
    #[must_use]
    pub fn reviewed_shop_source(
        &self,
        id: CaptureId,
        checked: &ShopTerminals,
        terminal: TerminalId,
    ) -> Option<ShopSource> {
        let source = self.source_on_side(id, terminal, checked.side())?;
        (checked.capture() == id
            && source.environment == checked.environment()
            && checked
                .candidates()
                .iter()
                .any(|item| item.terminal() == terminal))
        .then_some(source)
    }

    fn source_on_side(
        &self,
        id: CaptureId,
        terminal: TerminalId,
        side: TradeSide,
    ) -> Option<ShopSource> {
        let &position = self.positions.get(&id)?;
        let FolderAssignment::Ready(ready) = self.images.get(position)?.resolve(&self.history)
        else {
            return None;
        };
        let time = ready.origin().time;
        if matches!(time.instant(), CaptureInstant::Uncertain(_)) {
            return None;
        }
        let channel = ready.channel();
        let scan =
            ScanForGrouping::new(id, Some(terminal), Some(side), channel, time.instant()).ok()?;
        Some(ShopSource {
            scan,
            number: position + 1,
            terminal,
            side,
            channel,
            environment: ready.environment(),
            assignment_source: ready.source(),
            time,
        })
    }
}

fn sole_terminal(location: &LocationHints) -> Option<TerminalId> {
    let LocationHints::Candidates(candidates) = location else {
        return None;
    };
    let &[terminal] = candidates.as_slice() else {
        return None;
    };
    Some(terminal)
}

fn common_side(rows: &[ShopPreviewRow]) -> Option<TradeSide> {
    let side = rows.first()?.side?;
    rows.iter()
        .all(|row| row.side == Some(side))
        .then_some(side)
}

impl ShopSource {
    pub(crate) const fn grouping_scan(self) -> ScanForGrouping {
        self.scan
    }

    /// Returns whether both images share a frozen UEX target and form a single report group.
    #[must_use]
    pub fn can_compare(self, other: Self) -> bool {
        self.environment == other.environment
            && ReportGrouper::default().can_pair(&self.scan, &other.scan)
    }

    /// Checks the exact admission and channel decision independently of queue order.
    #[must_use]
    pub fn matches_import(self, image: ImportedCapture) -> bool {
        let origin = image.origin();
        origin.id == self.capture()
            && origin.time == self.time
            && image.assignment()
                == FrozenAssignment::Bound {
                    channel: self.channel,
                    environment: self.environment,
                    source: self.assignment_source,
                }
    }

    /// Returns the image's content identity.
    #[must_use]
    pub const fn capture(self) -> CaptureId {
        self.scan.capture()
    }

    /// Returns the one-based queue position in admission order.
    #[must_use]
    pub const fn number(self) -> usize {
        self.number
    }

    /// Returns the sole suggested terminal.
    #[must_use]
    pub const fn terminal(self) -> TerminalId {
        self.terminal
    }

    /// Returns the side common to every visible row.
    #[must_use]
    pub const fn side(self) -> TradeSide {
        self.side
    }

    /// Returns the UEX environment bound when the game channel was chosen.
    #[must_use]
    pub const fn environment(self) -> UexEnvironment {
        self.environment
    }

    /// Returns the original capture time and its provenance.
    #[must_use]
    pub const fn time(self) -> CaptureTime {
        self.time
    }

    /// Returns the assigned game channel.
    #[must_use]
    pub const fn channel(self) -> GameEnvironment {
        self.channel
    }

    /// Compares the sections of two compatible queue images without establishing report membership.
    #[must_use]
    pub fn continuity(
        self,
        preview: &ShopPreview,
        other: Self,
        second: &ShopPreview,
    ) -> Option<ShopContinuity> {
        if !self.can_compare(other)
            || preview.side() != Some(self.side)
            || second.side() != Some(other.side)
        {
            return None;
        }
        let sources = [(self, preview), (other, second)];
        let [Some(a), Some(b)] =
            sources.map(|(source, view)| view.scan(source.capture(), source.time.instant()))
        else {
            return Some(ShopContinuity {
                scroll: ScrollCoverage::Unknown,
                continued: None,
                partial_only: Vec::new(),
                names: NameUncertainty::default(),
            });
        };
        let group = StitchingService::new(self.side).stitch(&[a, b]).ok()?;
        let coverage = group.coverage();
        // Leading cards share one assignment, before the first local heading.
        let continued = sources.into_iter().find_map(|(source, view)| {
            let id = source.capture();
            let assignment = coverage.assignment(id, view.first_leading()?)?;
            matches!(assignment, SectionAssignment::Inherited(_)).then_some(id)
        });
        Some(ShopContinuity {
            scroll: coverage.order().coverage().clone(),
            continued,
            partial_only: group.partial_only().collect(),
            names: group.name_uncertainty(),
        })
    }
}

/// Read-only continuity between two unconfirmed shop previews.
#[derive(Debug)]
pub struct ShopContinuity {
    scroll: ScrollCoverage,
    continued: Option<CaptureId>,
    partial_only: Vec<CommodityId>,
    names: NameUncertainty,
}

impl ShopContinuity {
    /// Returns identities seen only on partial cards across both readings.
    #[must_use]
    pub fn partial_only(&self) -> &[CommodityId] {
        &self.partial_only
    }

    /// Returns the reasons to recheck original name readings from both images.
    #[must_use]
    pub const fn name_uncertainty(&self) -> NameUncertainty {
        self.names
    }

    /// Returns only the geometric coverage of the scroll track.
    #[must_use]
    pub const fn scroll(&self) -> &ScrollCoverage {
        &self.scroll
    }

    /// Reports whether a supported open section continues onto this image.
    #[must_use]
    pub fn continues(&self, id: CaptureId) -> bool {
        self.continued == Some(id)
    }
}
