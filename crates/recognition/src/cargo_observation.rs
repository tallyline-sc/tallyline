// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal transcriptions of one card's cargo boxes.

use crate::cargo_boxes::CargoBoxes;
use crate::cargo_row;
use crate::confidence::Confidence;
use crate::raw_transcription::RawField;
use std::num::NonZeroU32;
use tallyline_reference_data::api::model::Terminal;
use tallyline_shared_kernel::api::model::ContainerSize;

const MAX_FIELD_BYTES: usize = 512;

/// A reason to withhold an optional cargo reading for review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoFinding {
    /// The observed order skips or repeats a size, or goes backwards.
    NonContiguous,
    /// The measured number of boxes differs from the number of literal sizes.
    BoxCount(usize),
    /// No reliable outline count corroborates the legible sizes.
    UncertainBoxes,
    /// A size exceeds the terminal's known positive maximum in SCU.
    TerminalLimit(NonZeroU32),
    /// The reader did not supply a valid list of literal sizes.
    Unreadable,
}

/// A supplied size list with its independently measured box count and reading score.
pub struct CargoObservation<'a> {
    text: SizeText<'a>,
    boxes: CargoBoxes,
    confidence: Confidence,
}

enum SizeText<'a> {
    Raw(&'a RawField<String>),
    Located(Option<&'a [ContainerSize]>),
}

impl<'a> CargoObservation<'a> {
    /// Associates the original transcription with the visible boxes on the same card.
    #[must_use]
    pub const fn new(
        text: &'a RawField<String>,
        boxes: CargoBoxes,
        confidence: Confidence,
    ) -> Self {
        Self {
            text: SizeText::Raw(text),
            boxes,
            confidence,
        }
    }

    pub(crate) const fn located(sizes: Option<&'a [ContainerSize]>, boxes: CargoBoxes) -> Self {
        Self {
            text: SizeText::Located(sizes),
            boxes,
            confidence: Confidence::CONFIRM,
        }
    }

    pub(crate) fn evaluate(
        self,
        terminal: &Terminal,
        mut record: impl FnMut(CargoFinding),
    ) -> Result<(Vec<ContainerSize>, Confidence), Confidence> {
        let sizes = self
            .sizes()
            .ok_or_else(|| self.confidence.lower(Confidence::CORRECT))?;
        let mut score = self.confidence;
        let mut flag = |reason| {
            record(reason);
            let cap = match reason {
                CargoFinding::UncertainBoxes => Confidence::SELECT,
                CargoFinding::BoxCount(_)
                | CargoFinding::NonContiguous
                | CargoFinding::TerminalLimit(_) => Confidence::CONFIRM,
                CargoFinding::Unreadable => Confidence::CORRECT,
            };
            score = score.lower(cap);
        };
        if !contiguous(&sizes) {
            flag(CargoFinding::NonContiguous);
        }
        match self.boxes {
            CargoBoxes::Count(count) if count != sizes.len() => flag(CargoFinding::BoxCount(count)),
            CargoBoxes::Uncertain => flag(CargoFinding::UncertainBoxes),
            CargoBoxes::Count(_) => {}
        }
        if let Some(limit) = terminal.exceeded_container_limit(&sizes) {
            flag(CargoFinding::TerminalLimit(limit));
        }
        Ok((sizes, score))
    }

    fn sizes(&self) -> Option<Vec<ContainerSize>> {
        match self.text {
            SizeText::Raw(RawField::Read(text)) => literals(text),
            SizeText::Raw(RawField::Unreadable) => None,
            SizeText::Located(sizes) => sizes.map(<[ContainerSize]>::to_vec),
        }
    }
}

pub(crate) fn contiguous(sizes: &[ContainerSize]) -> bool {
    !sizes.is_empty()
        && ContainerSize::ALL
            .windows(sizes.len())
            .any(|run| run == sizes)
}

pub(crate) fn literals(text: &str) -> Option<Vec<ContainerSize>> {
    if text.len() > MAX_FIELD_BYTES {
        return None;
    }
    if text.contains(',') {
        parse_sizes(text.split(',').map(str::trim_ascii))
    } else {
        parse_sizes(text.split_ascii_whitespace())
    }
}

fn parse_sizes<'a>(tokens: impl Iterator<Item = &'a str>) -> Option<Vec<ContainerSize>> {
    let mut sizes = Vec::new();
    for token in tokens {
        if sizes.len() == ContainerSize::ALL.len() {
            return None;
        }
        sizes.push(cargo_row::literal_size(token)?);
    }
    (!sizes.is_empty()).then_some(sizes)
}
