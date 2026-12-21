// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source diagnostics independent of untranslated text and private paths.

/// The first issue in one template area, with a one-based line number.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemplateIssue {
    /// The parser refused the source.
    Syntax(usize),
    /// An expression or entry is outside the template grammar.
    Unsupported(usize),
    /// Input or expression complexity exceeded a bound.
    Limit(usize),
    /// The message is absent from the British English area.
    Unknown(usize),
    /// The message ID occurs more than once.
    Duplicate(usize),
    /// A required message is missing at the end of the area.
    Missing(usize, &'static str),
    /// Named parameters differ from the source.
    Variables(usize),
    /// A protected value differs from the trusted source.
    Protected(usize),
}

impl std::fmt::Display for TemplateIssue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (line, reason) = match self {
            Self::Syntax(line) => (line, "invalid Fluent syntax"),
            Self::Unsupported(line) => (line, "unsupported template syntax"),
            Self::Limit(line) => (line, "template limit exceeded"),
            Self::Unknown(line) => (line, "unknown message in this area"),
            Self::Duplicate(line) => (line, "duplicate message"),
            Self::Missing(line, name) => {
                return write!(formatter, "{line}: missing message {name}");
            }
            Self::Variables(line) => (line, "variable mismatch"),
            Self::Protected(line) => (line, "protected text changed"),
        };
        write!(formatter, "{line}: {reason}")
    }
}

impl std::error::Error for TemplateIssue {}
