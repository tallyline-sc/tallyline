// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Character similarity in basis points for normalised, nonempty names.

pub(crate) const FULL: usize = 10_000;
const PREFIX_LIMIT: usize = 4;
const WINKLER_MINIMUM: usize = 7_000;
const EDIT_WEIGHT: usize = 3;

pub(crate) fn similarity(observed: &[char], candidate: &[char]) -> usize {
    let length = observed.len().max(candidate.len());
    if observed.is_empty() || candidate.is_empty() {
        return 0;
    }
    if observed == candidate {
        return FULL;
    }
    let edit = FULL * (length - distance(observed, candidate)) / length;
    let winkler = jaro_winkler(observed, candidate);
    (EDIT_WEIGHT * edit + winkler) / (EDIT_WEIGHT + 1)
}

fn distance(left: &[char], right: &[char]) -> usize {
    let mut row: Vec<_> = (1..=right.len()).collect();
    let mut current = right.len();
    let letters = left.iter().enumerate();
    for (index, letter) in letters {
        let mut diagonal = index;
        current = index + 1;
        let columns = row.iter_mut().zip(right);
        for (above, other) in columns {
            let substitution = diagonal + usize::from(letter != other);
            current = substitution.min(current.min(*above) + 1);
            diagonal = std::mem::replace(above, current);
        }
    }
    current
}

fn jaro_winkler(left: &[char], right: &[char]) -> usize {
    let radius = (left.len().max(right.len()) / 2).saturating_sub(1);
    let mut slots: Vec<_> = right.iter().map(|&ch| (ch, false)).collect();
    let mut matches = Vec::new();
    let letters = left.iter().enumerate();
    for (index, &ch) in letters {
        let span = index.saturating_sub(radius)..right.len().min(index + radius + 1);
        let Some(window) = slots.get_mut(span) else {
            break;
        };
        if let Some(slot) = window.iter_mut().find(|slot| !slot.1 && slot.0 == ch) {
            slot.1 = true;
            matches.push(ch);
        }
    }
    let count = matches.len();
    if count == 0 {
        return 0;
    }
    let paired = slots
        .into_iter()
        .filter_map(|(ch, used)| used.then_some(ch));
    let swaps = matches
        .into_iter()
        .zip(paired)
        .filter(|(a, b)| a != b)
        .count();
    let order = FULL - FULL * swaps / (2 * count);
    let jaro = (FULL * count / left.len() + FULL * count / right.len() + order) / 3;
    if jaro <= WINKLER_MINIMUM {
        return jaro;
    }
    let prefix = left
        .iter()
        .zip(right)
        .take(PREFIX_LIMIT)
        .take_while(|(a, b)| a == b)
        .count();
    jaro + prefix * (FULL - jaro) / 10
}
