// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic admission of typed field commits and explicit manual actions.

use crate::manual_editor::ManualEditor;
use crate::number_text::DecimalInput;
use std::num::NonZeroU8;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::Report;
use tallyline_shared_kernel::api::model::{PricePerScu, TradeSide};

pub(crate) struct ManualFrame {
    pub(crate) edits: Vec<ManualEdit>,
    pub(crate) actions: Vec<ManualEdit>,
    pub(crate) invalid: bool,
    pub(crate) editing: bool,
}

impl ManualFrame {
    pub(crate) fn new(actions: Vec<ManualEdit>) -> Self {
        Self {
            edits: Vec::new(),
            actions,
            invalid: false,
            editing: false,
        }
    }
    pub(crate) fn finish(
        mut self,
        editor: &mut ManualEditor,
        report: &Report,
        snapshot: &ReferenceSnapshot,
    ) -> bool {
        if !self.actions.is_empty() {
            self.edits.clear();
            if !self.actions.iter().any(|action| matches!(action, ManualEdit::ChangeKey(key) if key.terminal() != report.key().terminal())) {
                collect(optional(&editor.faction_affinity), report.faction_affinity(), ManualEdit::FactionAffinity, &mut self.edits, &mut self.invalid);
            }
            for row in &editor.rows {
                if self
                    .actions
                    .iter()
                    .any(|action| matches!(action, ManualEdit::TakeOver(id) if *id == row.id))
                {
                    continue;
                }
                if let Some(stored) = report.rows().iter().find(|stored| stored.id() == row.id) {
                    collect(
                        price(&row.price),
                        stored.price(),
                        |value| ManualEdit::Price(row.id, value),
                        &mut self.edits,
                        &mut self.invalid,
                    );
                    collect(
                        row.stock.parsed(),
                        stored.stock(),
                        |value| ManualEdit::Stock(row.id, value),
                        &mut self.edits,
                        &mut self.invalid,
                    );
                    collect(
                        status(
                            &row.status,
                            || stored.status(),
                            snapshot,
                            editor.side.unwrap_or(report.key().side()),
                        ),
                        stored.status(),
                        |value| ManualEdit::Status(row.id, value),
                        &mut self.edits,
                        &mut self.invalid,
                    );
                }
            }
        }
        self.edits.retain(|edit| match edit {
            ManualEdit::FactionAffinity(value) => report.faction_affinity() != *value,
            ManualEdit::Price(id, value) => report
                .rows()
                .iter()
                .any(|row| row.id() == *id && row.price() != *value),
            ManualEdit::Stock(id, value) => report
                .rows()
                .iter()
                .any(|row| row.id() == *id && row.stock() != *value),
            ManualEdit::Status(id, value) => report
                .rows()
                .iter()
                .any(|row| row.id() == *id && row.status() != *value),
            ManualEdit::AddCommodity(_) | ManualEdit::TakeOver(_) | ManualEdit::ChangeKey(_) => {
                true
            }
        });
        let mut context = Vec::new();
        for action in self.actions {
            if matches!(action, ManualEdit::ChangeKey(_)) {
                context.push(action);
            } else {
                self.edits.push(action);
            }
        }
        context.extend(self.edits);
        if !context.is_empty() {
            editor.queue_edits(context, snapshot.clone());
        }
        self.invalid
    }
}

pub(crate) fn price(input: &DecimalInput) -> Result<Option<PricePerScu>, ()> {
    let value = input.parsed()?;
    if value.is_some_and(PricePerScu::is_zero) {
        return Err(());
    }
    Ok(value)
}

pub(crate) fn status(
    text: &str,
    stored: impl FnOnce() -> Option<NonZeroU8>,
    snapshot: &ReferenceSnapshot,
    side: TradeSide,
) -> Result<Option<NonZeroU8>, ()> {
    let value = optional(text)?;
    if let Some(code) = value
        && !snapshot
            .status_levels()
            .map_or_else(|| value == stored(), |levels| levels.contains(side, code))
    {
        return Err(());
    }
    Ok(value)
}

pub(crate) fn optional<T: std::str::FromStr>(text: &str) -> Result<Option<T>, ()> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        text.trim().parse().map(Some).map_err(|_| ())
    }
}

fn collect<T: PartialEq>(
    input: Result<Option<T>, ()>,
    stored: Option<T>,
    edit: impl FnOnce(Option<T>) -> ManualEdit,
    edits: &mut Vec<ManualEdit>,
    invalid: &mut bool,
) {
    match input {
        Ok(value) => {
            if value != stored {
                edits.push(edit(value));
            }
        }
        Err(()) => *invalid = true,
    }
}
