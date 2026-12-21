// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Confirmed folder choices and path evidence for one session.

use super::filter_form::{Drafts, Edit, Filters};
use crate::catalogue::Message;
use std::collections::HashMap;
use tallyline_capture::api::model::{
    CaptureFolders, EnvironmentChoice, FolderChangeError, WatchedFolder,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::FolderLocation;

#[derive(Default)]
pub(super) struct Session {
    folders: CaptureFolders,
    channels: HashMap<FolderLocation, GameEnvironment>,
    notice: Option<(Message, usize)>,
}

impl Session {
    pub(super) fn folders(&self) -> &CaptureFolders {
        &self.folders
    }

    #[must_use]
    pub(super) fn notice(&self) -> Option<(Message, usize)> {
        self.notice
    }

    pub(super) fn channel(&self, folder: &WatchedFolder) -> Option<GameEnvironment> {
        self.channels.get(folder.location()).copied()
    }

    pub(super) fn confirm(
        &mut self,
        folder: WatchedFolder,
        channel: Option<GameEnvironment>,
    ) -> Result<(), FolderChangeError> {
        self.folders = self.folders.confirm(folder)?;
        if let (Some(folder), Some(value)) = (self.folders.folders().last(), channel) {
            self.channels.insert(folder.location().clone(), value);
        }
        self.notice = None;
        Ok(())
    }

    pub(super) fn revise(
        &mut self,
        drafts: &mut Drafts,
        index: usize,
        event: Event,
    ) -> Option<FolderLocation> {
        let folder = self.folders.folders().get(index)?;
        let change = match event {
            Event::Folder(change) => change,
            Event::Filters(edit) => {
                self.notice = None;
                Change::Filters(drafts.update(folder, edit)?)
            }
        };
        let removed = self.apply(index, change);
        if let Some(location) = &removed {
            drafts.remove(location);
        }
        removed
    }

    /// Returns the location whose pending access check must be forgotten.
    fn apply(&mut self, index: usize, change: Change) -> Option<FolderLocation> {
        let folder = self.folders.folders().get(index)?;
        let number = index + 1;
        let removing = matches!(change, Change::Remove);
        let (result, message) = change.apply(&self.folders, folder);
        match result {
            Ok(updated) => {
                let removed = removing.then(|| folder.location().clone());
                if let Some(location) = &removed {
                    self.channels.remove(location);
                }
                self.folders = updated;
                self.notice = message.map(|key| (key, number));
                removed
            }
            Err(
                FolderChangeError::Duplicate
                | FolderChangeError::Missing
                | FolderChangeError::Stale
                | FolderChangeError::ChangedLocation,
            ) => {
                self.notice = Some((Message::SettingsFolderChanged, number));
                None
            }
        }
    }
}

pub(super) enum Event {
    Folder(Change),
    Filters(Edit),
}

pub(super) enum Change {
    Channel(EnvironmentChoice),
    Filters(Filters),
    Disable,
    Enable,
    Remove,
}

impl Change {
    fn apply(
        self,
        folders: &CaptureFolders,
        folder: &WatchedFolder,
    ) -> (Result<CaptureFolders, FolderChangeError>, Option<Message>) {
        match self {
            Self::Channel(choice) => (
                folders.revise(folder, folder.clone().with_environment(choice)),
                None,
            ),
            Self::Filters(filters) => (
                folders.revise(
                    folder,
                    folder
                        .clone()
                        .with_selection(filters.selection)
                        .with_cutoff(filters.cutoff),
                ),
                Some(Message::SettingsFolderAppliedFilters),
            ),
            Self::Disable => (
                folders.revise(folder, folder.clone().disable()),
                Some(Message::SettingsFolderDeactivated),
            ),
            Self::Enable => (
                folders.revise(folder, folder.clone().enable()),
                Some(Message::SettingsFolderActivated),
            ),
            Self::Remove => (folders.remove(folder), Some(Message::SettingsFolderRemoved)),
        }
    }
}
