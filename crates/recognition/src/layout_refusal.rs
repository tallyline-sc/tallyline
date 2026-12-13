// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refusals shared by the card and text measurement checks.

/// Geometry cannot be assessed as one capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutRefusal {
    /// Invalid margin or list outside the rectified shop panel.
    Viewport,
    /// More than 128 candidates in one capture.
    CardLimit,
    /// Non-finite or inconsistent card extents.
    Card,
    /// A measured glyph lies outside its field or cannot be projected.
    Glyph,
    /// Too many glyphs for a single field.
    GlyphLimit,
}
