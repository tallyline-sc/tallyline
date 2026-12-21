// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard navigation shared by local shop candidates.

use crate::api::Catalogue;
use crate::attachment_controls::action;
use crate::catalogue::Message;
use egui::{Button, Id, Ui};

pub(crate) struct Page<'a, T> {
    pub(crate) options: &'a [T],
    focus_first: bool,
    return_to: Option<Id>,
}

impl<'a, T> Page<'a, T> {
    pub(crate) fn show(
        ui: &mut Ui,
        catalogue: &Catalogue,
        start: &mut usize,
        items: &'a [T],
        [previous, next]: [Message; 2],
    ) -> Self {
        const PAGE_SIZE: usize = 8;
        let mut focus_first = false;
        if items.len() > PAGE_SIZE {
            if action(ui, catalogue, previous, *start > 0) {
                *start = start.saturating_sub(PAGE_SIZE);
                focus_first = true;
            }
            if action(ui, catalogue, next, *start + PAGE_SIZE < items.len()) {
                *start += PAGE_SIZE;
                focus_first = true;
            }
        }
        let visible = items.get(*start..).unwrap_or_default();
        Self {
            options: visible.get(..PAGE_SIZE).unwrap_or(visible),
            focus_first,
            return_to: None,
        }
    }

    pub(crate) fn choose(&mut self, ui: &mut Ui, label: &str, selected: bool) -> bool {
        let button = Button::new(tallyline_egui::button_text(label))
            .selected(selected)
            .wrap();
        let response = ui.add(button);
        if self.focus_first {
            response.request_focus();
            self.focus_first = false;
        }
        if selected || self.return_to.is_none() {
            self.return_to = Some(response.id);
        }
        crate::control_focus::retain(ui, &response);
        response.clicked()
    }

    pub(crate) fn restore_focus(&self, ui: &Ui) {
        if let Some(id) = self.return_to {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
}
