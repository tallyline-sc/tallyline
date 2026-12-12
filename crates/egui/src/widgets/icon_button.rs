// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Tallyline icon button widget.

use crate::Icon;
use egui::{Button, Response, RichText, Role, Ui, Widget, WidgetInfo};

const BUTTON_ICON_SIZE: f32 = 20.0;

/// A compact icon with a visible text label.
pub struct IconButton<'a> {
    /// Icon to display.
    pub icon: Icon,
    /// Button label.
    pub label: &'a str,
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let icon = RichText::new(self.icon.glyph()).font(Icon::font(BUTTON_ICON_SIZE));
        let response = ui.add(Button::new((icon, crate::button_text(self.label))).wrap());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label));
        response
    }
}
