// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Name comparison across the mapped commodity catalogue.

use crate::api::model::ReferenceSnapshot;
use crate::name_tokens::NameLimit;
use crate::{name_score, name_tokens};
use std::collections::BTreeSet;
use tallyline_shared_kernel::api::model::CommodityId;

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

/// Global results including alternatives for unreliable name readings.
#[derive(Default)]
pub struct NameMatches {
    contenders: BTreeSet<CommodityId>,
    neighbours: BTreeSet<CommodityId>,
}

impl NameMatches {
    /// Returns close scores and unresolved distinctions, sorted by identity.
    #[must_use]
    pub fn contenders(self) -> Vec<CommodityId> {
        self.contenders.into_iter().collect()
    }

    /// Includes near-duplicates when the reader cannot certify a distinguishing token.
    #[must_use]
    pub fn alternatives(mut self) -> Vec<CommodityId> {
        self.contenders.append(&mut self.neighbours);
        self.contenders()
    }
}

const MAX_CELLS: usize = 4_000_000;
const MAX_CATALOGUE_BYTES: usize = 1_048_576;
const MAX_SPELLINGS: usize = 16_384;

struct ScoredName {
    id: CommodityId,
    score: usize,
    spelling: String,
}

struct Comparison {
    observed: Vec<char>,
    joined: Option<Vec<char>>,
    cells: usize,
    bytes: usize,
    scores: Vec<ScoredName>,
}

impl Comparison {
    fn add(&mut self, id: CommodityId, name: &str) -> Result<(), NameLimit> {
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

    fn catalogue(
        &mut self,
        snapshot: &ReferenceSnapshot,
        localised: &[(CommodityId, &str)],
    ) -> Result<(), NameLimit> {
        let capacity = MAX_SPELLINGS
            .checked_sub(localised.len())
            .ok_or(NameLimit)?;
        let mut available = BTreeSet::new();
        for item in snapshot.commodity_entries() {
            if self.scores.len() >= capacity {
                return Err(NameLimit);
            }
            if !localised.is_empty() {
                available.insert(item.id());
            }
            self.add(item.id(), item.name())?;
        }
        for &(id, name) in localised {
            if available.contains(&id) {
                self.add(id, name)?;
            }
        }
        Ok(())
    }
}

impl ReferenceSnapshot {
    /// Compares the full mapped vocabulary with the supplied card spelling.
    ///
    /// # Errors
    /// Returns a limit failure before any partial results can be used.
    pub fn commodity_name_matches(
        &self,
        text: &str,
        localised: &[(CommodityId, &str)],
        settings: NameSettings,
    ) -> Result<NameMatches, NameLimit> {
        let reading = name_tokens::normalise(text)?;
        let mut comparison = Comparison {
            observed: reading.chars().collect(),
            joined: name_tokens::joined_letters(text, &reading)?,
            cells: MAX_CELLS,
            bytes: MAX_CATALOGUE_BYTES,
            scores: Vec::new(),
        };
        comparison.catalogue(self, localised)?;
        let scores = &comparison.scores;
        let Some(winner) = scores
            .iter()
            .max_by_key(|item| (item.score, &item.spelling))
        else {
            return Ok(NameMatches::default());
        };
        if winner.score < settings.minimum {
            return unresolved(scores, &reading, text, settings.short_token);
        }
        Ok(contenders(scores, winner, &reading, settings))
    }
}

fn contenders(
    scores: &[ScoredName],
    winner: &ScoredName,
    reading: &str,
    settings: NameSettings,
) -> NameMatches {
    let mut result = NameMatches::default();
    for item in scores {
        if winner.score - item.score < settings.margin {
            result.contenders.insert(item.id);
            continue;
        }
        if item.id == winner.id {
            continue;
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
                result.contenders.insert(item.id);
            }
            None => {}
        }
    }
    result
}

fn unresolved(
    scores: &[ScoredName],
    reading: &str,
    text: &str,
    limit: usize,
) -> Result<NameMatches, NameLimit> {
    let words: Vec<_> = reading.split_whitespace().collect();
    let mut result = NameMatches::default();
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
