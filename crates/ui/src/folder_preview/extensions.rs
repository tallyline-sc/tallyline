// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared controls for suffixes and subfolder traversal.

use super::controls;
use super::filter_form::{FileTypes, MAX_FILTER_CHARS};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Response, Ui};

pub(super) struct TypeControls {
    pub(super) extensions: Response,
    pub(super) depth: Response,
}

impl TypeControls {
    #[must_use]
    pub(super) fn changed(&self) -> bool {
        self.extensions.changed() || self.depth.changed()
    }
}

impl FileTypes {
    pub(super) fn input(&mut self, ui: &mut Ui, catalogue: &Catalogue) -> TypeControls {
        let filter = controls::input(
            ui,
            &mut self.extensions,
            catalogue.label(Message::SettingsFolderTypes),
            catalogue.label(Message::SettingsFolderHint),
            MAX_FILTER_CHARS,
        );
        let recursive = ui.checkbox(
            &mut self.recursive,
            catalogue.label(Message::SettingsFolderRecursive),
        );
        control_focus::retain(ui, &recursive);
        TypeControls {
            extensions: filter,
            depth: recursive,
        }
    }
}
