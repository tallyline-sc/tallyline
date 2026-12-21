// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session edits keep the original exclusive bound until a replacement is supplied.

use super::utc;
use crate::catalogue::Message;
use std::collections::HashMap;
use tallyline_capture::api::model::{FolderDepth, FolderSelection, ImportCutoff, WatchedFolder};
use tallyline_shared_kernel::api::model::FolderLocation;

pub(super) struct Filters {
    pub(super) selection: FolderSelection,
    pub(super) cutoff: ImportCutoff,
}

pub(super) struct FilterForm {
    pub(super) types: FileTypes,
    pub(super) date: String,
    pub(super) any_age: bool,
    pub(super) error: Option<Message>,
    pub(super) generation: u64,
    original: ImportCutoff,
}

impl FilterForm {
    fn new(folder: &WatchedFolder, generation: u64) -> Self {
        Self {
            types: FileTypes::from_selection(folder.selection()),
            date: String::new(),
            generation,
            error: None,
            any_age: folder.cutoff().lower_bound().is_none(),
            original: folder.cutoff(),
        }
    }

    #[must_use]
    pub(super) fn hint(&self) -> Message {
        if self.original.lower_bound().is_some() {
            Message::SettingsFolderEditFormat
        } else {
            Message::SettingsFolderRequireDate
        }
    }

    pub(super) fn changed(&mut self, field: Target) {
        if self.error.map(Target::for_error) == Some(field) {
            self.error = None;
        }
    }

    fn validate(&self) -> Result<Filters, Message> {
        let selection = self.types.selection()?;
        let cutoff = if self.any_age {
            ImportCutoff::include_older()
        } else {
            let time = utc::parse(&self.date)?
                .or(self.original.lower_bound())
                .ok_or(Message::SettingsFolderDateError)?;
            ImportCutoff::newer_than(time)
        };
        Ok(Filters { selection, cutoff })
    }
}

pub(super) const MAX_FILTER_CHARS: usize = 256;

#[derive(Default)]
pub(super) struct FileTypes {
    pub(super) recursive: bool,
    pub(super) extensions: String,
}

impl FileTypes {
    fn from_selection(selection: &FolderSelection) -> Self {
        let extensions = if selection.uses_default_extensions() {
            String::new()
        } else {
            selection.extensions().join(",")
        };
        Self {
            recursive: selection.depth() == FolderDepth::Recursive,
            extensions,
        }
    }

    pub(super) fn selection(&self) -> Result<FolderSelection, Message> {
        let depth = if self.recursive {
            FolderDepth::Recursive
        } else {
            FolderDepth::Direct
        };
        if self.extensions.is_empty() {
            return Ok(FolderSelection::new(depth));
        }
        if self.extensions.chars().count() > MAX_FILTER_CHARS {
            return Err(Message::SettingsFolderListLength);
        }
        if self.extensions.contains(char::is_control) {
            return Err(Message::SettingsFolderListControl);
        }
        let types: Vec<_> = self.extensions.split(',').map(str::trim).collect();
        if types.iter().any(|suffix| suffix.is_empty()) {
            return Err(Message::SettingsFolderListEmpty);
        }
        FolderSelection::with_extensions(depth, &types).map_err(|_| Message::SettingsFolderInvalid)
    }
}

pub(super) enum Edit {
    Open,
    Apply,
    Cancel,
}

#[derive(Default)]
pub(super) struct Drafts {
    forms: HashMap<FolderLocation, FilterForm>,
    generation: u64,
    focus: Option<(FolderLocation, Target)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Edit,
    Extensions,
    Date,
}

impl Target {
    #[must_use]
    pub(super) fn for_error(error: Message) -> Self {
        if error == Message::SettingsFolderDateError {
            Self::Date
        } else {
            Self::Extensions
        }
    }
}

impl Drafts {
    pub(super) fn get_mut(&mut self, location: &FolderLocation) -> Option<&mut FilterForm> {
        self.forms.get_mut(location)
    }

    pub(super) fn take_focus(&mut self, location: &FolderLocation) -> Option<Target> {
        self.focus
            .take_if(|(pending, _)| pending == location)
            .map(|(_, target)| target)
    }

    pub(super) fn remove(&mut self, location: &FolderLocation) {
        self.forms.remove(location);
        self.focus.take_if(|(pending, _)| pending == location);
    }

    pub(super) fn update(&mut self, folder: &WatchedFolder, edit: Edit) -> Option<Filters> {
        let location = folder.location();
        match edit {
            Edit::Open => {
                self.generation = self.generation.wrapping_add(1);
                self.forms
                    .insert(location.clone(), FilterForm::new(folder, self.generation));
                self.focus = Some((location.clone(), Target::Extensions));
                None
            }
            Edit::Cancel => {
                self.close(location);
                None
            }
            Edit::Apply => {
                let form = self.forms.get_mut(location)?;
                match form.validate() {
                    Ok(filters) => {
                        self.close(location);
                        Some(filters)
                    }
                    Err(error) => {
                        form.error = Some(error);
                        self.focus = Some((location.clone(), Target::for_error(error)));
                        None
                    }
                }
            }
        }
    }

    fn close(&mut self, location: &FolderLocation) {
        self.forms.remove(location);
        self.focus = Some((location.clone(), Target::Edit));
    }
}
