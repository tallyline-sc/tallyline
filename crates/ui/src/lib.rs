// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Tallyline desktop shell, legal unit and user-driven view commands.

#![forbid(unsafe_code)]

mod background_failure;
mod dialog_presenter;
mod state;

mod catalogue;
mod fan_kit;
mod fonts;
mod gallery_controls;
mod group_evidence;
mod group_hints;
mod group_inputs;
mod group_overview;
mod group_readings;
mod group_review;

mod connection_test;
mod control_focus;
mod diagnostic_form;
mod diagnostics;
mod folder_preview;
mod inspection_ticket;
mod local_command;
mod location_check;
mod ocr_browser;
mod ocr_combine;
mod ocr_comparison;
mod ocr_difference;
mod ocr_fields;
mod ocr_merge;
mod ocr_navigation;
mod ocr_order_view;
mod ocr_originals;
mod ocr_panels;
mod ocr_reading;
mod ocr_save;
mod ocr_split;
mod ocr_view;
mod panel_check;
mod panel_display;
mod panel_reading;
mod panel_space;
mod pending_action;
mod shell;
mod shell_content;
mod shell_metrics;
mod shell_navigation;
mod shell_status;
mod shop_cards;
mod shop_check;
mod shop_comparison;
mod shop_fields;
mod shop_image;
mod shop_options;
mod shop_terminal;
mod shop_zoom;
mod staff_notice;
mod status_line;

mod activation;
pub mod api;
mod desktop;
mod game_witness;
mod legal_views;
mod licence_browser;
mod licence_text_viewer;
mod licences;
mod theme;

mod updates;

mod reference_browser;

mod manual_age;
mod manual_cargo;
mod manual_editor;
mod manual_frame;
mod manual_input;
mod manual_rows;
mod manual_views;
mod reference_views;

mod attachment_crop;
mod attachment_editor;
mod attachment_image;

mod attachment_controls;
mod attachment_corners;
mod attachment_viewport;
mod attachment_views;
mod capture_inspection;
mod capture_recovery;
mod outline_fields;
mod panel_inspection;

mod credentials;
mod manual_confirmation;
mod manual_decision;
mod manual_review;
mod manual_review_details;
mod manual_review_text;
mod manual_review_views;

mod build_presentation;
mod stock_settings;
mod version_stamp_settings;

mod submission_queue;

mod submission_control;

mod submission_controls;
mod submission_feedback;

mod submission_settings;

mod submission_waiting;

mod submission_wake;

mod submission_accounts;

mod number_text;
mod settings_page;

mod submission_rejected;
mod submission_unknown;

mod unknown_attempt;

mod submission_partial;

mod resolution_queue_action;

mod submission_quota;
