// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared text and work limits for comparisons against a mapped vocabulary.

use crate::name_tokens::NameLimit;
use crate::{name_score, name_tokens};
use std::collections::BTreeSet;

/// Minimum name agreement and separation on a 10,000-point scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameSettings {
    minimum: usize,
    margin: usize,
    short_token: usize,
}

/// The match floor or minimum separation would weaken the defaults or exceed full agreement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidNameSettings;

impl NameSettings {
    /// Tightens the minimum similarity and global margin in basis points.
    ///
    /// # Errors
    /// Requires a minimum in 8,500..=10,000 and a margin in 300..=10,000.
    pub fn new(minimum: u16, margin: u16) -> Result<Self, InvalidNameSettings> {
        let defaults = Self::default();
        let minimum = usize::from(minimum);
        let margin = usize::from(margin);
        if !(defaults.minimum..=name_score::FULL).contains(&minimum)
            || !(defaults.margin..=name_score::FULL).contains(&margin)
        {
            return Err(InvalidNameSettings);
        }
        Ok(Self {
            minimum,
            margin,
            ..defaults
        })
    }
}

impl Default for NameSettings {
    fn default() -> Self {
        Self {
            minimum: 8_500,
            margin: 300,
            short_token: 4,
        }
    }
}

pub(crate) struct Matches<Id> {
    pub(crate) contenders: BTreeSet<Id>,
    pub(crate) neighbours: BTreeSet<Id>,
    pub(crate) shared_spelling: bool,
    pub(crate) numbered: bool,
    pub(crate) number_conflict: bool,
}

impl<Id> Default for Matches<Id> {
    fn default() -> Self {
        Self {
            contenders: BTreeSet::new(),
            neighbours: BTreeSet::new(),
            shared_spelling: false,
            numbered: false,
            number_conflict: false,
        }
    }
}

const MAX_CELLS: usize = 4_000_000;
const MAX_CATALOGUE_BYTES: usize = 1_048_576;
pub(crate) const MAX_SPELLINGS: usize = 16_384;

struct ScoredName<Id> {
    id: Id,
    score: usize,
    spelling: String,
}

pub(crate) struct Comparison<'text, Id> {
    text: &'text str,
    reading: String,
    observed: Vec<char>,
    joined: Option<Vec<char>>,
    cells: usize,
    bytes: usize,
    scores: Vec<ScoredName<Id>>,
}

impl<'text, Id: Copy + Ord> Comparison<'text, Id> {
    pub(crate) fn new(text: &'text str) -> Result<Self, NameLimit> {
        let reading = name_tokens::normalise(text)?;
        Ok(Self {
            text,
            observed: reading.chars().collect(),
            joined: name_tokens::joined_letters(text, &reading)?,
            reading,
            cells: MAX_CELLS,
            bytes: MAX_CATALOGUE_BYTES,
            scores: Vec::new(),
        })
    }

    pub(crate) fn reading(&self) -> &str {
        &self.reading
    }

    pub(crate) fn add(&mut self, id: Id, name: &str) -> Result<(), NameLimit> {
        if self.scores.len() >= MAX_SPELLINGS {
            return Err(NameLimit);
        }
        self.bytes = self.bytes.checked_sub(name.len()).ok_or(NameLimit)?;
        let spelling = name_tokens::normalise(name)?;
        let candidate: Vec<_> = spelling.chars().collect();
        let mut score = 0;
        let variants = std::iter::once(&self.observed).chain(&self.joined);
        for reading in variants {
            self.cells = self
                .cells
                .checked_sub(reading.len() * candidate.len())
                .ok_or(NameLimit)?;
            score = score.max(name_score::similarity(reading, &candidate));
        }
        self.scores.push(ScoredName {
            id,
            score,
            spelling,
        });
        Ok(())
    }

    pub(crate) fn exclude_spelling(&mut self, spelling: &str) {
        self.scores
            .retain(|candidate| candidate.spelling != spelling);
    }

    pub(crate) fn finish(self, settings: NameSettings) -> Result<Matches<Id>, NameLimit> {
        let reading = self.reading;
        let scores = &self.scores;
        let Some(winner) = scores
            .iter()
            .max_by_key(|item| (item.score, &item.spelling))
        else {
            return Ok(Matches::default());
        };
        if winner.score < settings.minimum {
            return unresolved(scores, &reading, self.text, settings.short_token);
        }
        Ok(contenders(scores, winner, &reading, settings))
    }
}

fn contenders<Id: Copy + Ord>(
    scores: &[ScoredName<Id>],
    winner: &ScoredName<Id>,
    reading: &str,
    settings: NameSettings,
) -> Matches<Id> {
    let mut result = Matches {
        contenders: scores
            .iter()
            .filter(|item| item.spelling == winner.spelling)
            .map(|item| item.id)
            .collect(),
        shared_spelling: true,
        numbered: winner.spelling.chars().any(char::is_numeric),
        number_conflict: name_tokens::numbered_words(reading)
            .ne(name_tokens::numbered_words(&winner.spelling)),
        ..Matches::default()
    };
    for item in scores {
        if item.spelling == winner.spelling {
            continue;
        }
        if winner.score - item.score < settings.margin && result.contenders.insert(item.id) {
            result.shared_spelling = false;
        }
        match name_tokens::exact_distinction(
            reading,
            &winner.spelling,
            &item.spelling,
            settings.short_token,
        ) {
            Some(true) => {
                result.neighbours.insert(item.id);
            }
            Some(false) => {
                result.shared_spelling = false;
                result.contenders.insert(item.id);
            }
            None => continue,
        }
        result.numbered |= item.spelling.chars().any(char::is_numeric);
    }
    result
}

fn unresolved<Id: Copy + Ord>(
    scores: &[ScoredName<Id>],
    reading: &str,
    text: &str,
    limit: usize,
) -> Result<Matches<Id>, NameLimit> {
    let words: Vec<_> = reading.split_whitespace().collect();
    let mut result = Matches::default();
    let prefix = text
        .trim()
        .split_once('\n')
        .map(|(first, _)| name_tokens::normalise(first))
        .transpose()?
        .filter(|first| scores.iter().any(|item| item.spelling == *first));
    for item in scores {
        if name_tokens::matches_stem(&words, &item.spelling, limit)
            || prefix.as_ref().is_some_and(|first| {
                item.spelling == *first || name_tokens::continues(&item.spelling, first)
            })
        {
            result.contenders.insert(item.id);
        }
    }
    if result.contenders.len() < 2 {
        result.contenders.clear();
    }
    Ok(result)
}
