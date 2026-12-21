// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Name spelling and exact evidence for local differences.

/// The full name comparison would exceed its resource bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameLimit;

const MAX_NAME_BYTES: usize = 4096;

pub(crate) fn normalise(text: &str) -> Result<String, NameLimit> {
    if text.len() > MAX_NAME_BYTES {
        return Err(NameLimit);
    }
    let field = text.trim_start();
    let mut name = String::new();
    let words = field
        .strip_prefix("[!]")
        .unwrap_or(field)
        .split_whitespace();
    for word in words {
        if !name.is_empty() {
            name.push(' ');
        }
        for glyph in word.chars() {
            match glyph {
                'ﬀ' => name.push_str("ff"),
                'ﬁ' => name.push_str("fi"),
                'ﬂ' => name.push_str("fl"),
                'ﬃ' => name.push_str("ffi"),
                'ﬄ' => name.push_str("ffl"),
                'ﬅ' | 'ﬆ' => name.push_str("st"),
                _ => name.extend(glyph.to_lowercase()),
            }
        }
    }
    Ok(name)
}

pub(crate) fn joined_letters(text: &str, reading: &str) -> Result<Option<Vec<char>>, NameLimit> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let (Some(first), Some(second)) = (lines.next(), lines.next()) else {
        return Ok(None);
    };
    if lines.next().is_some() {
        return Err(NameLimit);
    }
    if !first.ends_with(char::is_alphabetic) || !second.starts_with(char::is_alphabetic) {
        return Ok(None);
    }
    let joined = normalise(&format!("{first}{second}"))?;
    Ok((joined != reading).then(|| joined.chars().collect()))
}

pub(crate) fn numbered_words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_numeric))
}

pub(crate) fn continues(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|tail| tail.starts_with(' '))
}

pub(crate) fn matches_stem(reading: &[&str], name: &str, limit: usize) -> bool {
    let name: Vec<_> = name.split_whitespace().collect();
    if name.len() < 2 || reading.is_empty() {
        return false;
    }
    let shared = reading
        .iter()
        .zip(&name)
        .take_while(|(a, b)| a == b)
        .count();
    let (_, remaining) = name.split_at(shared);
    let Some((token, suffix)) = remaining.split_first() else {
        return false;
    };
    let (_, observed) = reading.split_at(shared);
    protected(token, limit)
        && (observed == suffix
            || observed
                .split_first()
                .is_some_and(|(word, tail)| protected(word, limit) && tail == suffix))
}

pub(crate) fn exact_distinction(
    reading: &str,
    winner: &str,
    candidate: &str,
    limit: usize,
) -> Option<bool> {
    if !winner.contains(' ')
        && !candidate.contains(' ')
        && (winner.chars().any(char::is_numeric) || candidate.chars().any(char::is_numeric))
        && !same_numbered_label(winner, candidate)
    {
        return None;
    }
    if continues(candidate, winner) {
        return Some(reading.split_whitespace().count() <= winner.split_whitespace().count());
    }
    let mut first = winner.split_whitespace();
    let mut other = candidate.split_whitespace();
    let mut observed = reading.split_whitespace();
    loop {
        let left = first.next()?;
        let read = observed.next();
        let Some(right) = other.next() else {
            return (protected(left, limit) && first.next().is_none())
                .then(|| read == Some(left) && observed.next().is_none());
        };
        if left == right {
            continue;
        }
        let replaced =
            protected(left, limit) && protected(right, limit) && first.clone().eq(other.clone());
        let inserted = protected(left, limit)
            && first
                .clone()
                .eq(std::iter::once(right).chain(other.clone()));
        let omitted =
            protected(right, limit) && std::iter::once(left).chain(first.clone()).eq(other);
        return (replaced || inserted || omitted)
            .then(|| read == Some(left) && observed.count() == first.count());
    }
}

fn protected(word: &str, limit: usize) -> bool {
    let word = word.trim_matches(|ch: char| !ch.is_alphanumeric());
    word.chars().count() <= limit
        || word.chars().any(char::is_numeric)
        || word.chars().all(|ch| "ivxlcdm".contains(ch))
}

fn same_numbered_label(left: &str, right: &str) -> bool {
    fn stem(word: &str) -> Option<&str> {
        word.find(char::is_numeric)
            .and_then(|offset| word.get(..offset))
    }
    matches!((stem(left), stem(right)), (Some(a), Some(b)) if a == b)
}
