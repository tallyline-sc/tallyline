// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filesystem adapter operations.

pub mod model;

pub use crate::config::ConfigFile;
pub use crate::diagnostic_logs::DiagnosticLogFiles;
pub use crate::diagnostics::DiagnosticFileExport;
pub use crate::folder_scanner::preview::preview_folder;
pub use crate::folder_scanner::{FolderScanner, resolve_folder_location};
pub use crate::game_log::GameLogFiles;
pub use crate::global_ini::GlobalIni;
pub use crate::layout::StorageLayout;
pub use crate::logo::decode_logo;
pub use crate::panel_copies::{PanelCopies, read_ocr_panels};
pub use crate::panel_usage::{ocr_panel_space, ocr_panel_usage};
pub use crate::screenshot_folder::screenshot_folder_channel;
pub use crate::screenshot_name::screenshot_local_time;
pub use crate::stable_file::StableFileGate;
pub use crate::stable_file::import::{FolderImport, FolderRegister, recorded_name};
pub use crate::stable_file::register::FileRegister;
pub use crate::stable_file::schedule::ImportControl;
#[cfg(windows)]
pub use crate::stable_file::windows::WindowsFolderSource;

pub use crate::backup::BackupSetStore;
pub use crate::image_intake::read_image;
pub use crate::image_intake::read_image_file;
pub use crate::manual_attachment::{encode_manual_attachment, prepare_manual_attachment_file};
pub use crate::manual_panels::{prepare_manual_panel_file, read_panel_source};

pub use crate::private_artifact::write_private_artifact;
pub use crate::template_directory::create_template_directory;
pub use crate::template_sources::TemplateSources;

pub use crate::png_output::encode_raster_png;
pub use crate::working_copies::{ManualWorkingCopies, restore_manual_attachment};
