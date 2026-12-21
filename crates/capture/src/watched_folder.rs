// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-folder capture settings.

use crate::folder_environment::EnvironmentChoice;
use crate::folder_selection::{FolderDepth, FolderSelection};
use crate::import_cutoff::ImportCutoff;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::FolderLocation;

/// How a configured folder participates in intake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportMode {
    /// Scan only on an explicit import.
    #[default]
    Manual,
    /// Also watch for new files in this folder.
    Automatic {
        /// How the watcher should observe changes.
        method: WatchMethod,
        /// Whether to scan for files missed while inactive.
        catch_up: CatchUp,
    },
}

/// Preferred change detection for an automatically imported folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchMethod {
    /// Prefer file notifications and fall back to polling if unreliable.
    #[default]
    Notifications,
    /// Always poll this folder.
    Polling,
}

/// Intake of files added before a watcher starts or resumes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CatchUp {
    /// Scan existing files, applying the folder cutoff.
    #[default]
    Enabled,
    /// Observe only new arrivals.
    Disabled,
}

/// Folder configuration with the cutoff frozen at proposal time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchedFolder {
    location: FolderLocation,
    mode: ImportMode,
    enabled: bool,
    environment: EnvironmentChoice,
    selection: FolderSelection,
    cutoff: ImportCutoff,
}

impl WatchedFolder {
    /// Prepares an unregistered folder or returns None if its initial cutoff predates the epoch.
    #[must_use]
    pub fn propose(location: FolderLocation, clock: &impl Clock) -> Option<Self> {
        Some(Self::at_cutoff(
            location,
            ImportCutoff::for_new_folder(clock)?,
        ))
    }

    /// Prepares an unregistered folder with an explicit time policy.
    #[must_use]
    pub fn at_cutoff(location: FolderLocation, cutoff: ImportCutoff) -> Self {
        Self {
            location,
            mode: ImportMode::default(),
            enabled: true,
            environment: EnvironmentChoice::default(),
            selection: FolderSelection::new(FolderDepth::Direct),
            cutoff,
        }
    }

    /// Returns the selected spelling independently of the resolved scan root.
    #[must_use]
    pub const fn location(&self) -> &FolderLocation {
        &self.location
    }

    /// Returns the requested mode even while the folder is disabled.
    #[must_use]
    pub const fn mode(&self) -> ImportMode {
        self.mode
    }

    /// Reports whether the folder participates in intake after confirmation.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Includes this folder in intake again without changing its mode or cutoff.
    #[must_use]
    pub fn enable(self) -> Self {
        Self {
            enabled: true,
            ..self
        }
    }

    /// Suspends intake while retaining all configuration for later use.
    #[must_use]
    pub fn disable(self) -> Self {
        Self {
            enabled: false,
            ..self
        }
    }

    /// Returns the channel selection rule for this folder.
    #[must_use]
    pub const fn environment(&self) -> EnvironmentChoice {
        self.environment
    }

    /// Returns the shared rules for preview and intake.
    #[must_use]
    pub const fn selection(&self) -> &FolderSelection {
        &self.selection
    }

    /// Returns the lower bound applied to the attributed capture time.
    #[must_use]
    pub const fn cutoff(&self) -> ImportCutoff {
        self.cutoff
    }

    /// Chooses manual or automatic intake without implicitly enabling the folder.
    #[must_use]
    pub fn with_mode(self, mode: ImportMode) -> Self {
        Self { mode, ..self }
    }

    /// Chooses how to determine the channel of each imported image.
    #[must_use]
    pub fn with_environment(self, environment: EnvironmentChoice) -> Self {
        Self {
            environment,
            ..self
        }
    }

    /// Replaces the subfolder and extension policy for subsequent scans.
    #[must_use]
    pub fn with_selection(self, selection: FolderSelection) -> Self {
        Self { selection, ..self }
    }

    /// Changes the capture time filter without changing submission age limits.
    #[must_use]
    pub fn with_cutoff(self, cutoff: ImportCutoff) -> Self {
        Self { cutoff, ..self }
    }
}
