// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selectable terminal identity and source location labels.

use tallyline_shared_kernel::api::model::{ContainerSize, TerminalId, UexEnvironment};

/// Decoded terminal names and location context, none of which is a unique key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalText {
    /// The full terminal name.
    pub name: String,
    /// The terminal's abbreviated name.
    pub nickname: String,
    /// The API's display label.
    pub display_name: String,
    /// Available location names, retained for disambiguation.
    pub location: String,
}

/// One selectable commodity terminal identified by its UEX ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    id: TerminalId,
    text: TerminalText,
    location_names: Vec<String>,
    available_live: bool,
    max_container_size: Option<std::num::NonZeroU32>,
}

impl Terminal {
    /// Creates a terminal after the adapter excludes unsupported terminal types.
    #[must_use]
    pub const fn new(id: TerminalId, text: TerminalText, available_live: bool) -> Self {
        Self {
            id,
            text,
            location_names: Vec::new(),
            available_live,
            max_container_size: None,
        }
    }

    /// Sets the individual location labels and derives their display text.
    #[must_use]
    pub fn with_location_names(mut self, names: Vec<String>) -> Self {
        self.text.location = names.join(" / ");
        self.location_names = names;
        self
    }

    /// Returns the original location labels, empty for an unstructured display string.
    #[must_use]
    pub fn location_names(&self) -> &[String] {
        &self.location_names
    }

    /// Returns a changed terminal with its known maximum container size.
    #[must_use]
    pub const fn with_max_container_size(mut self, maximum: Option<std::num::NonZeroU32>) -> Self {
        self.max_container_size = maximum;
        self
    }

    /// Returns the maximum container size, absent when the API has no known limit.
    #[must_use]
    pub const fn max_container_size(&self) -> Option<std::num::NonZeroU32> {
        self.max_container_size
    }

    /// Returns the positive SCU limit if any observed container exceeds it.
    #[must_use]
    pub fn exceeded_container_limit(
        &self,
        sizes: &[ContainerSize],
    ) -> Option<std::num::NonZeroU32> {
        self.max_container_size()
            .filter(|limit| sizes.iter().any(|size| size.scu() > limit.get()))
    }

    /// Returns the numeric UEX identity.
    #[must_use]
    pub const fn id(&self) -> TerminalId {
        self.id
    }

    /// Returns decoded display and search text.
    #[must_use]
    pub const fn text(&self) -> &TerminalText {
        &self.text
    }

    /// Reports availability without applying LIVE flags to PTU.
    #[must_use]
    pub const fn available(&self, environment: UexEnvironment) -> bool {
        match environment {
            UexEnvironment::Live => self.available_live,
            UexEnvironment::Ptu => true,
        }
    }
}
