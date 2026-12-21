// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Non-modal queue advice for independent capture sources.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::time::Duration;
use tallyline_capture::api::model::CaptureOrigin;
use tallyline_recognition::api::model::{StrokeClipping, ToneFindings};
use tallyline_shared_kernel::api::model::{FolderLocation, Timestamp};

const DEFAULT_THRESHOLD: usize = 3;
const DEFAULT_GAP: Duration = Duration::from_secs(60 * 60);

/// Origin shared by captures that contribute to the same tone notice.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ToneSource {
    /// One configured screenshot folder, including its selected subfolders.
    Folder(FolderLocation),
    /// Files dropped directly onto the application.
    Drop,
    /// Deliberately pasted and automatically admitted clipboard images.
    Clipboard,
}

/// Repeated tone problem to describe in a single queue notice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToneNotice {
    /// Successive captures show low contrast, including suspected PQ.
    LowContrast,
    /// Successive captures show excessive stroke saturation.
    ClippedHighlights,
    /// Both runs reached the threshold on the same capture.
    Both,
}

#[derive(Clone, Copy, Default)]
struct Runs {
    washed: usize,
    clipped: usize,
    notice: Option<(usize, ToneNotice)>,
}

impl Runs {
    fn observe(self, regions: &[ToneFindings], threshold: usize, order: usize) -> Self {
        let washed = if regions.iter().any(|region| region.low_contrast().is_some()) {
            self.washed.saturating_add(1)
        } else {
            0
        };
        let clipped = if regions
            .iter()
            .any(|region| region.clipping() == StrokeClipping::ClippedHighlights)
        {
            self.clipped.saturating_add(1)
        } else {
            0
        };
        let notice = match (washed >= threshold, clipped >= threshold) {
            (true, true) => Some(ToneNotice::Both),
            (true, false) => Some(ToneNotice::LowContrast),
            (false, true) => Some(ToneNotice::ClippedHighlights),
            (false, false) => None,
        };
        Self {
            washed,
            clipped,
            notice: notice.map(|notice| (order, notice)),
        }
    }
}

/// Evidence for one admitted capture in a queue snapshot.
#[derive(Clone, Copy)]
pub struct QueueTone<'a> {
    origin: CaptureOrigin,
    source: &'a ToneSource,
    regions: &'a [ToneFindings],
}

impl<'a> QueueTone<'a> {
    /// Includes every measured region of the image, or none if the assessment was unavailable.
    #[must_use]
    pub const fn new(
        origin: CaptureOrigin,
        source: &'a ToneSource,
        regions: &'a [ToneFindings],
    ) -> Self {
        Self {
            origin,
            source,
            regions,
        }
    }
}

/// Consecutive tone evidence in one capture session.
pub struct ToneNoticeSession {
    threshold: usize,
    maximum_gap: Duration,
    dismissed: HashSet<ToneSource>,
    last_capture: Option<Timestamp>,
    notice_count: usize,
    sources: HashMap<ToneSource, Runs>,
}

impl Default for ToneNoticeSession {
    fn default() -> Self {
        Self {
            threshold: DEFAULT_THRESHOLD,
            maximum_gap: DEFAULT_GAP,
            dismissed: HashSet::new(),
            last_capture: None,
            notice_count: 0,
            sources: HashMap::new(),
        }
    }
}

impl ToneNoticeSession {
    /// Applies a non-zero consecutive capture count and an inclusive session gap.
    #[must_use]
    pub fn new(threshold: NonZeroUsize, maximum_gap: Duration) -> Self {
        Self {
            threshold: threshold.get(),
            maximum_gap,
            ..Self::default()
        }
    }

    /// Silences the source across gaps without changing per-capture evidence.
    #[must_use]
    pub fn dismiss(mut self, source: &ToneSource) -> Self {
        if let Some((source, _)) = self.sources.remove_entry(source) {
            self.dismissed.insert(source);
        } else if !self.dismissed(source) {
            self.dismissed.insert(source.clone());
        }
        self
    }

    /// Returns whether advice for this source is hidden.
    #[must_use]
    pub fn dismissed(&self, source: &ToneSource) -> bool {
        self.dismissed.contains(source)
    }

    /// Rebuilds the latest session from a complete queue snapshot, preserving dismissals.
    /// Each content hash counts once at its earliest capture time, with queue order breaking ties.
    #[must_use]
    pub fn for_queue(mut self, evidence: &[QueueTone<'_>]) -> Self {
        self.sources.clear();
        self.last_capture = None;
        self.notice_count = 0;
        let mut ordered: Vec<_> = evidence.iter().collect();
        ordered.sort_by_key(|row| row.origin.time.timestamp());
        let mut seen = HashSet::new();
        for row in ordered {
            if seen.insert(row.origin.id) {
                self = self.observe(row.source, row.origin.time.timestamp(), row.regions);
            }
        }
        self
    }

    /// Records all regions of one distinct capture in capture-time order.
    #[must_use]
    pub fn observe(
        mut self,
        source: &ToneSource,
        captured_at: Timestamp,
        regions: &[ToneFindings],
    ) -> Self {
        if self
            .last_capture
            .is_some_and(|last| !captured_at.follows_within(last, self.maximum_gap))
        {
            self.sources.clear();
            self.notice_count = 0;
        }
        self.last_capture = Some(captured_at);
        if self.dismissed(source) {
            return self;
        }
        let runs = if let Some(runs) = self.sources.get_mut(source) {
            runs
        } else {
            self.sources.entry(source.clone()).or_default()
        };
        if runs.notice.is_none() {
            *runs = runs.observe(regions, self.threshold, self.notice_count);
            if runs.notice.is_some() {
                self.notice_count = self.notice_count.saturating_add(1);
            }
        }
        self
    }

    /// Returns the current queue notice for the selected source.
    #[must_use]
    pub fn notice(&self, source: &ToneSource) -> Option<ToneNotice> {
        self.sources.get(source)?.notice.map(|(_, notice)| notice)
    }

    /// Transfers visible advice in the order in which the sources first qualified.
    #[must_use]
    pub fn into_notices(self) -> Vec<(ToneSource, ToneNotice)> {
        let mut notices: Vec<_> = self
            .sources
            .into_iter()
            .filter_map(|(source, runs)| {
                let (order, notice) = runs.notice?;
                Some((order, source, notice))
            })
            .collect();
        notices.sort_unstable_by_key(|(order, _, _)| *order);
        notices
            .into_iter()
            .map(|(_, source, notice)| (source, notice))
            .collect()
    }
}
