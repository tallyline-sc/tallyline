// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keep keyboard targets visible across focus and content changes.

const MIN_LAYOUT_SHIFT: f32 = 1.0;

#[derive(Clone, Copy)]
struct KeyboardTarget {
    id: egui::Id,
    pass: u64,
    offset: f32,
    visible: bool,
}

pub(crate) fn retain(ui: &egui::Ui, response: &egui::Response) {
    retain_rect(ui, response, response.rect);
}

pub(crate) fn retain_labelled(ui: &egui::Ui, response: &egui::Response, label: &egui::Response) {
    let both = label.rect.union(response.rect);
    let target = if both.height() <= ui.clip_rect().height() {
        both
    } else {
        response.rect
    };
    retain_rect(ui, response, target);
}

fn retain_rect(ui: &egui::Ui, response: &egui::Response, target: egui::Rect) {
    if !response.has_focus() {
        return;
    }
    let Some(area) = ui
        .stack()
        .iter()
        .find(|ancestor| ancestor.kind() == Some(egui::UiKind::ScrollArea))
    else {
        return self::reveal(ui, response);
    };
    let key = area.scope_id.with("visible-keyboard-target");
    let offset = response.rect.top() - area.max_rect.top();
    let pass = ui.ctx().cumulative_pass_nr();
    let visible = ui.clip_rect().contains_rect(response.rect);
    let displaced = ui.data_mut(|data| {
        let previous = data.get_temp::<KeyboardTarget>(key);
        data.insert_temp(
            key,
            KeyboardTarget {
                id: response.id,
                pass,
                offset,
                visible,
            },
        );
        previous.is_some_and(|target| {
            target.visible
                && target.id == response.id
                && target.pass.checked_add(1) == Some(pass)
                && (offset - target.offset).abs() >= MIN_LAYOUT_SHIFT
        })
    });
    if !visible && (displaced || response.gained_focus()) {
        self::scroll(ui, target);
    }
}

pub(crate) fn reveal(ui: &egui::Ui, response: &egui::Response) {
    if response.gained_focus() && !ui.clip_rect().contains_rect(response.rect) {
        self::scroll(ui, response.rect);
    }
}

fn scroll(ui: &egui::Ui, target: egui::Rect) {
    ui.scroll_to_rect_animation(target, None, egui::style::ScrollAnimation::none());
}
