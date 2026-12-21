// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Protect aliases encountered across all active folders without storing their names.

use super::{AuthorisedFolder, CaptureFileRegister};
use std::collections::BTreeSet;
use tallyline_adapter_files::api as files;
use tallyline_adapter_storage::api::StorageError;
use tallyline_adapter_storage::api::model::{OriginalPresence, RegisterRetention};
use tallyline_capture::api::model::CaptureFolders;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::CaptureId;

const MAX_ALIASES: usize = 4096;

pub(super) type Aliases = BTreeSet<CaptureId>;

impl<C: Clock, F: AuthorisedFolder> CaptureFileRegister<C, F> {
    pub(crate) fn track_aliases(&mut self) {
        self.aliases = Some(Aliases::new());
    }

    pub(super) fn protect(&mut self, id: CaptureId) {
        if let Some(seen) = &mut self.aliases {
            if seen.len() == MAX_ALIASES && !seen.contains(&id) {
                self.aliases = None;
            } else {
                seen.insert(id);
            }
        }
    }

    pub(crate) fn prune(
        &mut self,
        folders: &CaptureFolders,
        retention: RegisterRetention,
        cancelled: impl FnMut() -> bool,
    ) -> Result<(), StorageError> {
        let Some(aliases) = self.aliases.take() else {
            return Ok(());
        };
        self.storage
            .prune_processed_files(self.clock.now(), retention, cancelled, |file| {
                if aliases.contains(&file.id) {
                    return OriginalPresence::Present;
                }
                for folder in folders.active() {
                    if let Some(name) = files::recorded_name(folder, file.path) {
                        return self.source.original_presence(folders, folder, name);
                    }
                }
                OriginalPresence::Unknown
            })?;
        Ok(())
    }
}
