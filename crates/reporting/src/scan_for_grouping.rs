// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Identity and grouping evidence of a single scan.

use crate::api::model::{GroupingError, ReportKey};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::model::{CaptureId, TerminalId, Timestamp, TradeSide};

/// A scan ready for grouping, including unresolved readings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanForGrouping {
    capture: CaptureId,
    terminal: Option<TerminalId>,
    side: Option<TradeSide>,
    environment: GameEnvironment,
    instant: CaptureInstant,
}

impl ScanForGrouping {
    /// Preserves the known parts of the grouping key and the original time evidence.
    ///
    /// # Errors
    /// Refuses a zero terminal identity even when the side remains unknown.
    pub fn new(
        capture: CaptureId,
        terminal: Option<TerminalId>,
        side: Option<TradeSide>,
        environment: GameEnvironment,
        instant: CaptureInstant,
    ) -> Result<Self, GroupingError> {
        if terminal == Some(TerminalId(0)) {
            return Err(GroupingError::InvalidTerminal);
        }
        Ok(Self {
            capture,
            terminal,
            side,
            environment,
            instant,
        })
    }

    /// Returns the content identity of the source capture.
    #[must_use]
    pub const fn capture(&self) -> CaptureId {
        self.capture
    }

    /// Returns the recording time and its certainty.
    #[must_use]
    pub const fn instant(&self) -> CaptureInstant {
        self.instant
    }

    pub(crate) const fn environment(&self) -> GameEnvironment {
        self.environment
    }

    pub(crate) fn key(&self) -> Result<Option<ReportKey>, GroupingError> {
        self.terminal
            .zip(self.side)
            .map(|(terminal, side)| ReportKey::new(terminal, side, self.environment))
            .transpose()
            .map_err(|_| GroupingError::InvalidTerminal)
    }

    pub(crate) fn automatic_key(&self) -> Result<Option<ReportKey>, GroupingError> {
        match self.instant {
            CaptureInstant::Certain(_) => self.key(),
            CaptureInstant::Uncertain(_) => Ok(None),
        }
    }

    pub(crate) fn time(&self) -> Timestamp {
        match self.instant {
            CaptureInstant::Certain(time) | CaptureInstant::Uncertain(time) => time,
        }
    }

    pub(crate) fn display_order(&self) -> (Timestamp, CaptureId) {
        (self.time(), self.capture)
    }
}
