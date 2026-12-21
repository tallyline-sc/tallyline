// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versioned settings, bounded image codecs, owner-only directories and private exports.

#![forbid(unsafe_code)]

pub mod api;
mod config;
mod crop_directory;
mod file_metadata;
mod folder_scanner;
mod game_config;
mod game_log;
mod game_log_mapping;
mod game_log_parser;
mod global_ini;
mod layout;
mod log_time;
mod logo;
mod panel_config;
mod panel_copies;
mod panel_usage;
mod screenshot_folder;
mod screenshot_name;
mod stable_file;
mod witness_output;

mod update_config;
mod version_stamp_config;

mod backup;
mod image_intake;
mod manual_attachment;
mod manual_panels;

mod export_directory;
mod private_artifact;
mod template_directory;
mod template_sources;

mod diagnostic_logs;
mod diagnostics;
mod working_copies;

mod stock_config;

mod png_output;
mod submission_config;
mod ui_config;
