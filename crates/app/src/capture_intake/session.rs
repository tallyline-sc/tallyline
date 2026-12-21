// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop composition of the confirmed folder scan and durable file register.

use super::review;
use super::{AttachmentWorker, FolderScan, ImportEvents};
use crate::capture_register::CaptureFileRegister;
use crate::folder_preview::ModificationTimes;
use std::io;
use tallyline_adapter_files::api::{ConfigFile, StorageLayout, WindowsFolderSource};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_shared_kernel::api::Clock;
use tallyline_ui::api::model::{ImportRequest, ImportSelection};

impl<F> FolderScan<F> {
    fn session(folder: F, mapping: EnvironmentMapping) -> Self {
        Self {
            folder,
            mapping,
            stability: Default::default(),
            timing: Default::default(),
        }
    }
}

impl AttachmentWorker {
    /// Starts a confirmed desktop scan after rechecking the displayed mapping.
    ///
    /// # Errors
    /// Refuses stale settings, unavailable storage and a full or stopped image worker.
    pub fn import_session(
        &self,
        layout: &StorageLayout,
        clock: impl Clock + Send + 'static,
        request: ImportRequest,
        mut events: ImportEvents,
    ) -> io::Result<()> {
        let game =
            ConfigFile::new(layout.config().join("settings.json")).load_game_preferences()?;
        if !game.errors.is_empty() || game.settings.environment_mapping != request.mapping {
            return Err(io::Error::other("unconfirmed import mapping"));
        }
        let storage = SqliteReferenceCache::reopen(&layout.data().join("tallyline.db"))
            .map_err(|_| io::Error::other("file register unavailable"))?;
        let register = |storage| {
            CaptureFileRegister::for_folder(storage, clock, WindowsFolderSource::default())
        };
        events.ticket = Some(request.ticket);
        match request.selection {
            ImportSelection::Retry { folder, file } => {
                let selected = review::selected(&storage, &file)?;
                self.retry_file(
                    FolderScan::session(folder, request.mapping),
                    ModificationTimes,
                    register(storage),
                    selected,
                    |_| None,
                    events,
                )
            }
            ImportSelection::One(folder) => self.import_folder(
                FolderScan::session(folder, request.mapping),
                ModificationTimes,
                register(storage),
                |_| None,
                events,
            ),
            ImportSelection::All(folder) => self.import_all(
                FolderScan::session(folder, request.mapping),
                ModificationTimes,
                register(storage),
                Default::default(),
                |_| None,
                events,
            ),
        }
        .map_err(|_| io::Error::other("image worker unavailable"))?;
        Ok(())
    }
}
