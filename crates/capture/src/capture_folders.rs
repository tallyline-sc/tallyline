// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Confirmed screenshot folders in user-selected order.

use crate::watched_folder::WatchedFolder;

/// A folder change could not be applied to the current selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderChangeError {
    /// The same selected location is already configured.
    Duplicate,
    /// The selected folder is no longer configured.
    Missing,
    /// Another edit changed this folder's settings.
    Stale,
    /// A settings edit would change the selected path or its resolved target.
    ChangedLocation,
}

/// Confirmed folder settings, independent of the current availability of each directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureFolders(Vec<WatchedFolder>);

impl CaptureFolders {
    /// Returns every confirmed folder in insertion order, including disabled ones.
    #[must_use]
    pub fn folders(&self) -> &[WatchedFolder] {
        &self.0
    }

    /// Lists the folders eligible for a global manual import in either mode.
    pub fn active(&self) -> impl Iterator<Item = &WatchedFolder> {
        self.0.iter().filter(|folder| folder.enabled())
    }

    /// Appends a confirmed proposal without replacing any previous settings.
    ///
    /// # Errors
    /// Returns `Duplicate` for an already configured location.
    pub fn confirm(&self, proposal: WatchedFolder) -> Result<Self, FolderChangeError> {
        if self
            .0
            .iter()
            .any(|folder| folder.location().conflicts_with(proposal.location()))
        {
            return Err(FolderChangeError::Duplicate);
        }
        let mut folders = Vec::with_capacity(self.0.len() + 1);
        folders.extend_from_slice(&self.0);
        folders.push(proposal);
        Ok(Self(folders))
    }

    /// Replaces the settings for the same selected location in its original position.
    ///
    /// # Errors
    /// Rejects missing or stale settings and changes of location.
    pub fn revise(
        &self,
        expected: &WatchedFolder,
        updated: WatchedFolder,
    ) -> Result<Self, FolderChangeError> {
        if expected.location() != updated.location() {
            return Err(FolderChangeError::ChangedLocation);
        }
        let (before, after) = self.neighbours(expected)?;
        let mut folders = Vec::with_capacity(self.0.len());
        folders.extend_from_slice(before);
        folders.push(updated);
        folders.extend_from_slice(after);
        Ok(Self(folders))
    }

    /// Forgets one configured folder without affecting its files or import history.
    ///
    /// # Errors
    /// Rejects missing or stale settings.
    pub fn remove(&self, expected: &WatchedFolder) -> Result<Self, FolderChangeError> {
        let (before, after) = self.neighbours(expected)?;
        Ok(Self([before, after].concat()))
    }

    fn neighbours(
        &self,
        expected: &WatchedFolder,
    ) -> Result<(&[WatchedFolder], &[WatchedFolder]), FolderChangeError> {
        let index = self
            .0
            .iter()
            .position(|folder| folder.location() == expected.location())
            .ok_or(FolderChangeError::Missing)?;
        let (before, rest) = self.0.split_at(index);
        let (current, after) = rest.split_first().ok_or(FolderChangeError::Missing)?;
        if current != expected {
            return Err(FolderChangeError::Stale);
        }
        Ok((before, after))
    }
}
