// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Aligned digit choices after independent shape checks.

use crate::digit_evidence::{DigitEvidence, DigitThreshold, GlyphJudgement};
use crate::numeric_reading;
use crate::text_height::TextSize;

const CONFUSABLE: &[u8] = b"0689";

pub(crate) struct Variants {
    positions: Vec<usize>,
    pub(crate) changed: bool,
    pub(crate) witnessed: bool,
    pub(crate) unresolved: bool,
}

impl Variants {
    pub(crate) fn new(
        spelling: &mut [u8],
        digits: &[DigitEvidence],
        threshold: DigitThreshold,
        size: TextSize,
        uncertain_prefix: bool,
    ) -> Option<Self> {
        let mut variants = Self {
            positions: Vec::new(),
            changed: false,
            witnessed: false,
            unresolved: false,
        };
        let mut evidence = digits.iter();
        for (index, byte) in spelling.iter_mut().enumerate() {
            let digit = *byte;
            let mapped = numeric_reading::confusable_digit(char::from(digit));
            if !digit.is_ascii_digit() && mapped.is_none() {
                continue;
            }
            let item = evidence.next()?;
            let uncertain = mapped.is_some() || item.uncertain(threshold);
            let digit = mapped.map_or(Some(digit), |ch| u8::try_from(ch).ok())?;
            if size == TextSize::TextTooSmall || !CONFUSABLE.contains(&digit) {
                variants.unresolved |= uncertain;
                continue;
            }
            let judgement = if size == TextSize::Normal
                && mapped.is_none()
                && !(uncertain_prefix && index == 0)
            {
                item.topology
            } else {
                GlyphJudgement::Abstain
            };
            variants = variants.constrain(index, byte, uncertain, judgement)?;
        }
        evidence.next().is_none().then_some(variants)
    }

    fn constrain(
        mut self,
        index: usize,
        digit: &mut u8,
        uncertain: bool,
        judgement: GlyphJudgement,
    ) -> Option<Self> {
        match judgement {
            GlyphJudgement::Veto => return None,
            GlyphJudgement::Witness(shape) => {
                self.changed |= shape.byte() != *digit;
                self.witnessed |= uncertain || shape.byte() != *digit;
                *digit = shape.byte();
            }
            GlyphJudgement::Abstain if uncertain => {
                self.positions.push(index);
                self.unresolved = true;
            }
            GlyphJudgement::Abstain => (),
        }
        Some(self)
    }

    pub(crate) fn count(&self) -> Option<usize> {
        CONFUSABLE
            .len()
            .checked_pow(self.positions.len().try_into().ok()?)
    }

    pub(crate) fn spelling<'a>(&self, spelling: &'a mut [u8], mut rank: usize) -> Option<&'a str> {
        for &index in &self.positions {
            *spelling.get_mut(index)? = *CONFUSABLE.get(rank % CONFUSABLE.len())?;
            rank /= CONFUSABLE.len();
        }
        std::str::from_utf8(spelling).ok()
    }
}
