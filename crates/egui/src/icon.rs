// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Semantic review icons and themed button artwork.

use crate::symbols::{self, Symbol};
use egui::{Atom, Color32, Painter, Rect, Vec2};

impl Symbol {
    /// Reserves a square in a widget and draws the symbol in its foreground colour.
    #[must_use]
    pub fn atom(self, size: f32) -> Atom<'static> {
        Atom::paint(Vec2::splat(size), move |ui, args| {
            self.paint(ui.painter(), args.rect, args.fallback_text_color);
        })
    }
}

/// A confidence, review or reference state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// The reading needs confirmation.
    ConfirmReading,
    /// The user must choose among readings.
    SelectReading,
    /// The value needs correction.
    CorrectValue,
    /// The user entered the value.
    UserEntered,
    /// The user confirmed the value.
    Confirmed,
    /// OCR and AI agree.
    DoubleConfirmed,
    /// The row still needs review.
    Unreviewed,
    /// The value differs within tolerance.
    MinorDeviation,
    /// The value differs beyond tolerance.
    MajorDeviation,
    /// No reference is available.
    NoReference,
    /// The reference has expired.
    OutdatedReference,
}

impl Icon {
    /// All marked review states.
    pub const STATE_ICONS: [Self; 11] = [
        Self::ConfirmReading,
        Self::SelectReading,
        Self::CorrectValue,
        Self::UserEntered,
        Self::Confirmed,
        Self::DoubleConfirmed,
        Self::Unreviewed,
        Self::MinorDeviation,
        Self::MajorDeviation,
        Self::NoReference,
        Self::OutdatedReference,
    ];

    /// Returns the Tabler outline assigned to this state.
    #[must_use]
    pub const fn symbol(self) -> Symbol {
        match self {
            Self::ConfirmReading => symbols::EYE_QUESTION,
            Self::SelectReading => symbols::ARROW_FORK,
            Self::CorrectValue => symbols::EDIT,
            Self::UserEntered => symbols::PENCIL,
            Self::Confirmed => symbols::CIRCLE_CHECK,
            Self::DoubleConfirmed => symbols::CHECKS,
            Self::Unreviewed => symbols::CIRCLE,
            Self::MinorDeviation => symbols::ARROWS_RIGHT_LEFT,
            Self::MajorDeviation => symbols::ALERT_OCTAGON,
            Self::NoReference => symbols::DATABASE_QUESTION,
            Self::OutdatedReference => symbols::HISTORY,
        }
    }

    /// Draws this icon centred in the supplied rectangle.
    pub fn paint(self, painter: &Painter, rect: Rect, colour: Color32) {
        self.symbol().paint(painter, rect, colour);
    }
}
