// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inventory label comparison limited to selectable commodity terminals.

use crate::name_comparison::{Comparison, Matches, NameSettings};
use crate::name_tokens::NameLimit;
use crate::snapshot::ReferenceSnapshot;
use tallyline_shared_kernel::api::model::TerminalId;

const INVENTORY_PROMPT: &str = "select location";
/// Maximum number of distinct IDs in a complete terminal-name result.
pub const MAX_TERMINALS: usize = 128;

/// Observed text below the inventory heading.
#[derive(Clone, Copy)]
pub enum LocationEvidence<'text> {
    /// All characters were read without a conflicting observation.
    Complete(&'text str),
    /// A distinguishing character or part of the name is unreliable.
    Uncertain(&'text str),
}

impl LocationEvidence<'_> {
    /// Returns whether the complete inventory selector contains the empty-selection prompt.
    #[must_use]
    pub fn is_inventory_prompt(self) -> bool {
        let Self::Complete(text) = self else {
            return false;
        };
        Comparison::<TerminalId>::new(text)
            .is_ok_and(|comparison| self.prompt_matches(comparison.reading()))
    }

    fn prompt_matches(self, normalised: &str) -> bool {
        normalised == INVENTORY_PROMPT
            && matches!(self, Self::Complete(text) if !text.trim_start().starts_with("[!]"))
    }
}

/// Matching labels and the authority they grant to the assortment check.
pub enum TerminalNames {
    /// No reliable display or location candidate.
    Unknown,
    /// The inventory selector still shows its prompt.
    NoInventorySelected,
    /// Matches are confined to refinery labels.
    Refinery,
    /// One location spelling shared by all listed identities.
    Location(Vec<TerminalId>),
    /// The spelling itself is unsettled.
    Ambiguous(Vec<TerminalId>),
}

impl ReferenceSnapshot {
    /// Returns matching location and display identities in canonical order.
    ///
    /// # Errors
    /// Refuses a partial search when the name comparison budget is exhausted.
    pub fn terminal_name_matches(
        &self,
        evidence: LocationEvidence<'_>,
        settings: NameSettings,
        refinery_labels: &[&str],
    ) -> Result<TerminalNames, NameLimit> {
        let (LocationEvidence::Complete(text) | LocationEvidence::Uncertain(text)) = evidence;
        let mut comparison = Comparison::new(text)?;
        if evidence.prompt_matches(comparison.reading()) {
            return Ok(TerminalNames::NoInventorySelected);
        }
        if matches!(comparison.reading(), "" | INVENTORY_PROMPT) {
            return Ok(TerminalNames::Unknown);
        }
        for name in refinery_labels {
            comparison.add(None, name)?;
        }
        for terminal in self.terminal_entries() {
            let label = terminal.text();
            comparison.add(Some(terminal.id()), &label.display_name)?;
            if terminal.location_names().is_empty() && !label.location.is_empty() {
                comparison.add(Some(terminal.id()), &label.location)?;
                if label.location.contains(" / ") {
                    return Ok(TerminalNames::Unknown);
                }
            }
            for part in terminal.location_names() {
                comparison.add(Some(terminal.id()), part)?;
            }
        }
        comparison.exclude_spelling(INVENTORY_PROMPT);
        classify(comparison.finish(settings)?, evidence)
    }
}

fn classify(
    matches: Matches<Option<TerminalId>>,
    evidence: LocationEvidence<'_>,
) -> Result<TerminalNames, NameLimit> {
    let mut contenders = matches.contenders;
    let uncertain = matches!(evidence, LocationEvidence::Uncertain(_));
    if uncertain {
        contenders.extend(matches.neighbours);
    }
    let refinery = contenders.remove(&None);
    if contenders.is_empty() {
        return Ok(if refinery && !uncertain {
            TerminalNames::Refinery
        } else {
            TerminalNames::Unknown
        });
    }
    if contenders.len() > MAX_TERMINALS {
        return Err(NameLimit);
    }
    let ids = contenders.into_iter().flatten().collect();
    if !uncertain && matches.shared_spelling {
        Ok(TerminalNames::Location(ids))
    } else {
        Ok(TerminalNames::Ambiguous(ids))
    }
}
