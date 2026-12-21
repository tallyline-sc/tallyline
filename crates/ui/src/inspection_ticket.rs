// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session-local identity for panel inspection and reading requests.

/// Distinguishes successive local inspections across changes of file or outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InspectionTicket(
    /// Session-local sequence.
    pub u64,
);

#[derive(Default)]
pub(crate) struct InspectionSequence(u64);

impl InspectionSequence {
    pub(crate) fn next(&mut self) -> Option<InspectionTicket> {
        self.0 = self.0.checked_add(1)?;
        Some(InspectionTicket(self.0))
    }
}
