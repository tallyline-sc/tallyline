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
    /// Border measurement would exceed the sample or working memory budget.
    BorderLimit,
    /// Non-finite, inconsistent or overlapping card extents.
    Card,
    /// A measured glyph lies outside its field or cannot be projected.
    Glyph,
    /// Too many glyphs for a single field.
    GlyphLimit,
    /// Invalid extent of an observation in the shop panel.
    Field,
    /// Too many lines or too many UTF-8 bytes in one line.
    FieldLimit,
    /// The local reader could not finish the shop pass.
    Detector,
}
