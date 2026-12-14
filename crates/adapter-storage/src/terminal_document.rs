// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal cache documents with optional structured location names.

use crate::api::StorageError;
use serde::{Deserialize, Serialize};
use tallyline_reference_data::api::model::{Terminal, TerminalText, UexEnvironment};
use tallyline_shared_kernel::api::model::TerminalId;

#[derive(Serialize, Deserialize)]
struct TerminalDocument<Text = String, Names = Vec<String>> {
    id: u32,
    name: Text,
    nickname: Text,
    display_name: Text,
    location: Text,
    #[serde(default)]
    location_names: Names,
    available_live: bool,
    #[serde(default)]
    max_container_size: Option<std::num::NonZeroU32>,
}

impl TerminalDocument {
    fn terminal(self) -> Result<Terminal, StorageError> {
        let build = |location| {
            Terminal::new(
                TerminalId(self.id),
                TerminalText {
                    name: self.name,
                    nickname: self.nickname,
                    display_name: self.display_name,
                    location,
                },
                self.available_live,
            )
            .with_max_container_size(self.max_container_size)
        };
        if self.location_names.is_empty() {
            return Ok(build(self.location));
        }
        let terminal = build(String::new()).with_location_names(self.location_names);
        if terminal.text().location != self.location {
            return Err(StorageError::InvalidCache);
        }
        Ok(terminal)
    }
}

pub(crate) fn decode(payload: &str) -> Result<Vec<Terminal>, StorageError> {
    let documents: Vec<TerminalDocument> =
        serde_json::from_str(payload).map_err(|_| StorageError::InvalidCache)?;
    documents
        .into_iter()
        .map(TerminalDocument::terminal)
        .collect()
}

pub(crate) fn encode(terminals: &[Terminal]) -> serde_json::Result<String> {
    let documents = terminals
        .iter()
        .map(|terminal| TerminalDocument {
            id: terminal.id().0,
            name: &terminal.text().name,
            nickname: &terminal.text().nickname,
            display_name: &terminal.text().display_name,
            location: &terminal.text().location,
            location_names: terminal.location_names(),
            available_live: terminal.available(UexEnvironment::Live),
            max_container_size: terminal.max_container_size(),
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&documents)
}
