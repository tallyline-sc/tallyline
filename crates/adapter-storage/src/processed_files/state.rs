// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed failure codes without decoder output or source names.

use crate::api::StorageError;

/// Durable intake state that prevents automatic repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessingState {
    /// A worker has reserved the digest.
    Decoding,
    /// The previous writer ended before confirming the attempt.
    Interrupted,
    /// The image and its queue notification were committed together.
    Imported,
    /// A refusal requires an explicit retry.
    Failed(IntakeFailure),
}

impl ProcessingState {
    pub(super) fn refusal(self) -> Option<Refusal> {
        match self {
            Self::Interrupted => Some(Refusal::Interrupted),
            Self::Failed(reason) => Some(Refusal::Failed(reason)),
            Self::Decoding | Self::Imported => None,
        }
    }

    pub(super) fn parse(value: &str) -> Result<Self, StorageError> {
        match value {
            "decoding" => Ok(Self::Decoding),
            "interrupted" => Ok(Self::Interrupted),
            "imported" => Ok(Self::Imported),
            "unreadable" => Ok(Self::Failed(IntakeFailure::Unreadable)),
            "header" => Ok(Self::Failed(IntakeFailure::Header)),
            "memory" => Ok(Self::Failed(IntakeFailure::Memory)),
            "hdr" => Ok(Self::Failed(IntakeFailure::Hdr)),
            "colour" => Ok(Self::Failed(IntakeFailure::Colour)),
            "format" => Ok(Self::Failed(IntakeFailure::Format)),
            "size" => Ok(Self::Failed(IntakeFailure::Size)),
            "pixels" => Ok(Self::Failed(IntakeFailure::Pixels)),
            "profile" => Ok(Self::Failed(IntakeFailure::Profile)),
            "decode" => Ok(Self::Failed(IntakeFailure::Decode)),
            _ => Err(StorageError::InvalidCache),
        }
    }
}

/// Local reason for setting an image aside, without free text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntakeFailure {
    /// The source could not be read.
    Unreadable,
    /// The image header exceeded its limit.
    Header,
    /// The decode exceeded the memory budget.
    Memory,
    /// The container requires an SDR copy.
    Hdr,
    /// The colour encoding is unsupported.
    Colour,
    /// The image format is unsupported.
    Format,
    /// The encoded image exceeded its size limit.
    Size,
    /// The dimensions exceeded the pixel limit.
    Pixels,
    /// The colour profile exceeded its limit.
    Profile,
    /// The decoder could not read the image.
    Decode,
}

impl IntakeFailure {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Header => "header",
            Self::Memory => "memory",
            Self::Hdr => "hdr",
            Self::Colour => "colour",
            Self::Format => "format",
            Self::Size => "size",
            Self::Pixels => "pixels",
            Self::Profile => "profile",
            Self::Decode => "decode",
        }
    }
}

/// A stored outcome that prevents automatic decoding until explicit review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refusal {
    /// The previous worker ended without confirming the outcome.
    Interrupted,
    /// The image was set aside for a known reason.
    Failed(IntakeFailure),
}

impl Refusal {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Failed(reason) => reason.code(),
            Self::Interrupted => "interrupted",
        }
    }
}
