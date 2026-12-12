// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Named outlines shared by native widgets and the offline design reference.

use crate::outline::Outline;
use egui::{Color32, Painter, Rect};
use std::sync::Arc;

/// Stroke width in logical pixels for all display sizes.
pub const STROKE: f32 = 1.5;

/// A symbol in the embedded Tallyline catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol(&'static str);

impl Symbol {
    /// Returns the stable key used in the state dictionary.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// Returns the validated path elements for the offline specimen.
    #[must_use]
    pub fn svg_paths(self) -> Option<&'static str> {
        Outline::load(self.name()).as_ref().map(Outline::paths)
    }

    /// Paints the mark in the current text colour, centred in a square.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let id = egui::Id::unique(("tallyline-symbol", self.name()));
        let cached = painter.ctx().data_mut(|data| {
            data.get_temp_mut_or_insert_with(id, || Outline::load(self.name()).map(Arc::new))
                .clone()
        });
        if let Some(outline) = cached {
            outline.paint(painter, rect, color);
        } else {
            painter.rect_stroke(rect, 0, (STROKE, color), egui::StrokeKind::Inside);
        }
    }
}

macro_rules! catalogue {
    ($($key:ident => $name:literal),+ $(,)?) => {
        $(
            #[doc = concat!("The `", $name, "` outline.")]
            pub const $key: Symbol = Symbol($name);
        )+

        /// All named outlines, including the Tallyline game state.
        pub const ALL: &[(&str, Symbol)] = &[$(($name, $key)),+];
    };
}

catalogue! {
    ACCESSIBLE => "accessible",
    ACTIVITY_HEARTBEAT => "activity-heartbeat",
    ADJUSTMENTS_CHECK => "adjustments-check",
    ADJUSTMENTS_HORIZONTAL => "adjustments-horizontal",
    ALERT_CIRCLE => "alert-circle",
    ALERT_OCTAGON => "alert-octagon",
    ALERT_TRIANGLE => "alert-triangle",
    API => "api",
    ARROW_BACK_UP => "arrow-back-up",
    ARROW_FORK => "arrow-fork",
    ARROW_LEFT => "arrow-left",
    ARROW_RIGHT_CIRCLE => "arrow-right-circle",
    ARROWS_JOIN => "arrows-join",
    ARROWS_RIGHT_LEFT => "arrows-right-left",
    ARROWS_SPLIT => "arrows-split",
    ARROWS_UP_DOWN => "arrows-up-down",
    ASPECT_RATIO => "aspect-ratio",
    AUTOMATION => "automation",
    BAN => "ban",
    BASKET_QUESTION => "basket-question",
    BELL => "bell",
    BUG => "bug",
    BUILDING_FACTORY => "building-factory",
    BULB => "bulb",
    CALENDAR_OFF => "calendar-off",
    CALENDAR_X => "calendar-x",
    CAPTURE_OFF => "capture-off",
    CASH_REGISTER => "cash-register",
    CHECK => "check",
    CHECKLIST => "checklist",
    CHECKS => "checks",
    CHEVRON_DOWN => "chevron-down",
    CIRCLE => "circle",
    CIRCLE_ARROW_UP => "circle-arrow-up",
    CIRCLE_CHECK => "circle-check",
    CIRCLE_DOTTED => "circle-dotted",
    CIRCLE_MINUS => "circle-minus",
    CIRCLE_PAUSE => "circle-pause",
    CIRCLE_STOP => "circle-stop",
    CIRCLE_X => "circle-x",
    CLIPBOARD => "clipboard",
    CLIPBOARD_CHECK => "clipboard-check",
    CLOCK => "clock",
    CLOCK_CANCEL => "clock-cancel",
    CLOCK_COG => "clock-cog",
    CLOCK_DOWN => "clock-down",
    CLOCK_EDIT => "clock-edit",
    CLOCK_OFF => "clock-off",
    CLOCK_PAUSE => "clock-pause",
    CLOCK_QUESTION => "clock-question",
    CLOCK_UP => "clock-up",
    CLOUD => "cloud",
    CLOUD_CHECK => "cloud-check",
    CLOUD_DOWNLOAD => "cloud-download",
    CLOUD_OFF => "cloud-off",
    CLOUD_QUESTION => "cloud-question",
    COLOR_SWATCH => "color-swatch",
    COPY => "copy",
    CPU => "cpu",
    CPU_OFF => "cpu-off",
    CROP => "crop",
    DATABASE_OFF => "database-off",
    DATABASE_QUESTION => "database-question",
    DEVICE_DESKTOP_CHECK => "device-desktop-check",
    DEVICE_DESKTOP_UP => "device-desktop-up",
    DEVICE_GAMEPAD_2 => "device-gamepad-2",
    DEVICE_SD_CARD => "device-sd-card",
    DOWNLOAD => "download",
    EDIT => "edit",
    EQUAL => "equal",
    EXTERNAL_LINK => "external-link",
    EYE => "eye",
    EYE_OFF => "eye-off",
    EYE_QUESTION => "eye-question",
    FILE_ALERT => "file-alert",
    FILE_ARROW_LEFT => "file-arrow-left",
    FILE_CHECK => "file-check",
    FILE_DESCRIPTION => "file-description",
    FILE_MINUS => "file-minus",
    FILE_OFF => "file-off",
    FILE_PENCIL => "file-pencil",
    FILE_SEARCH => "file-search",
    FILE_TEXT => "file-text",
    FILE_TEXT_QUESTION => "file-text-question",
    FILE_TEXT_SEARCH => "file-text-search",
    FILE_TIME => "file-time",
    FILE_UPLOAD => "file-upload",
    FILTER => "filter",
    FLAG => "flag",
    FLASK => "flask",
    FLASK_OFF => "flask-off",
    FOLDER => "folder",
    FOLDER_OFF => "folder-off",
    FOLDER_QUESTION => "folder-question",
    FOLDER_SEARCH => "folder-search",
    FORMS => "forms",
    GAMEPAD_OFF => "gamepad-off",
    HDR => "hdr",
    HELP_CIRCLE => "help-circle",
    HISTORY => "history",
    HISTORY_OFF => "history-off",
    HISTORY_TOGGLE => "history-toggle",
    HOME => "home",
    HOURGLASS => "hourglass",
    HOURGLASS_EMPTY => "hourglass-empty",
    HOURGLASS_HIGH => "hourglass-high",
    HOURGLASS_LOW => "hourglass-low",
    HOURGLASS_OFF => "hourglass-off",
    ICONS => "icons",
    INBOX => "inbox",
    INFO_CIRCLE => "info-circle",
    KEY_OFF => "key-off",
    KEYBOARD => "keyboard",
    LANGUAGE_OFF => "language-off",
    LAYOUT => "layout",
    LAYOUT_DASHBOARD => "layout-dashboard",
    LIBRARY => "library",
    LINK_CHECK => "link-check",
    LINK_OFF => "link-off",
    LINK_QUESTION => "link-question",
    LINK_X => "link-x",
    LIST_DETAILS => "list-details",
    LIST_NUMBERS => "list-numbers",
    LOCK_CHECK => "lock-check",
    LOCK_COG => "lock-cog",
    LOCK_EXCLAMATION => "lock-exclamation",
    LOCK_OFF => "lock-off",
    LOCK_SEARCH => "lock-search",
    LOCK_X => "lock-x",
    MAIL_QUESTION => "mail-question",
    MAP_PIN_QUESTION => "map-pin-question",
    MAP_PIN_X => "map-pin-x",
    MENU_2 => "menu-2",
    MINUS => "minus",
    NETWORK_OFF => "network-off",
    PACKAGE => "package",
    PALETTE => "palette",
    PAPERCLIP => "paperclip",
    PENCIL => "pencil",
    PHOTO => "photo",
    PHOTO_CHECK => "photo-check",
    PHOTO_EXCLAMATION => "photo-exclamation",
    PHOTO_OFF => "photo-off",
    PHOTO_X => "photo-x",
    PLAYER_PAUSE => "player-pause",
    PLAYER_STOP => "player-stop",
    PLAYLIST_X => "playlist-x",
    PLUS => "plus",
    POWER => "power",
    PROGRESS_CHECK => "progress-check",
    PUZZLE_OFF => "puzzle-off",
    QUESTION_MARK => "question-mark",
    REFRESH => "refresh",
    REFRESH_ALERT => "refresh-alert",
    REFRESH_OFF => "refresh-off",
    RELOAD => "reload",
    REPEAT => "repeat",
    REPEAT_OFF => "repeat-off",
    REPLACE => "replace",
    REPORT_OFF => "report-off",
    REPORT_SEARCH => "report-search",
    RESTORE => "restore",
    ROSETTE_DISCOUNT_CHECK => "rosette-discount-check",
    SCAN => "scan",
    SCAN_EYE => "scan-eye",
    SEND => "send",
    SEND_OFF => "send-off",
    SETTINGS => "settings",
    SHIELD_QUESTION => "shield-question",
    SHIELD_X => "shield-x",
    SPEAKERPHONE => "speakerphone",
    SQUARE_CHECK => "square-check",
    STOPWATCH => "stopwatch",
    TABLE_MINUS => "table-minus",
    TAG => "tag",
    TAG_CHECK => "tag-check",
    TAG_EXCLAMATION => "tag-exclamation",
    TAG_OFF => "tag-off",
    TAG_QUESTION => "tag-question",
    TAG_X => "tag-x",
    THUMB_DOWN => "thumb-down",
    TIMELINE => "timeline",
    TOGGLE_LEFT => "toggle-left",
    TRASH => "trash",
    TRASH_X => "trash-x",
    TRENDING_UP => "trending-up",
    TYPOGRAPHY => "typography",
    USER_OFF => "user-off",
    USER_QUESTION => "user-question",
    USER_SEARCH => "user-search",
    WORLD => "world",
    WORLD_EXCLAMATION => "world-exclamation",
    WORLD_QUESTION => "world-question",
    X => "x",
    ZOOM_IN => "zoom-in",
    ZOOM_OUT => "zoom-out",
    ZOOM_QUESTION => "zoom-question",
    ZOOM_SCAN => "zoom-scan",
}
