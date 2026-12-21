// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keep keyboard targets visible across focus and content changes.

const MIN_LAYOUT_SHIFT: f32 = 1.0;

#[derive(Clone, Copy)]
struct KeyboardTarget {
    id: egui::Id,
    pass: u64,
    offset: f32,
    height: f32,
    viewport: f32,
    track_reflow: bool,
}

pub(crate) fn reveal_detail(ui: &egui::Ui, field: &egui::Response, mut detail: egui::Rect) {
    // At high zoom, reveal as much of the source as fits below the focused control.
    let height = ui.clip_rect().height() - ui.spacing().item_spacing.y;
    detail.max.y = detail.bottom().min(field.rect.top() + height);
    if detail.is_positive() {
        retain_with(ui, field, detail);
    } else {
        retain(ui, field);
    }
}

pub(crate) fn retain(ui: &egui::Ui, response: &egui::Response) {
    retain_rect(ui, response, response.rect);
}

pub(crate) fn retain_labelled(ui: &egui::Ui, response: &egui::Response, label: &egui::Response) {
    retain_with(ui, response, label.rect);
}

pub(crate) fn retain_with(ui: &egui::Ui, response: &egui::Response, related: egui::Rect) {
    let both = related.union(response.rect);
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
    let visible = ui.clip_rect().contains_rect(target);
    // AccessKit can request focus again on a control that kept its ID through reflow.
    let focus_requested = response.gained_focus()
        || ui.input(|input| {
            input.has_accesskit_action_request(response.id, egui::accesskit::Action::Focus)
        });
    let displaced = ui.data_mut(|data| {
        let previous = data.get_temp::<KeyboardTarget>(key);
        let height = response.rect.height();
        let viewport = ui.clip_rect().height();
        let shifted = previous.is_some_and(|target| {
            target.track_reflow
                && target.id == response.id
                && target.pass.checked_add(1) == Some(pass)
                && ((offset - target.offset).abs() >= MIN_LAYOUT_SHIFT
                    || (height - target.height).abs() >= MIN_LAYOUT_SHIFT
                    || (viewport - target.viewport).abs() >= MIN_LAYOUT_SHIFT)
        });
        data.insert_temp(
            key,
            KeyboardTarget {
                id: response.id,
                pass,
                offset,
                height,
                viewport,
                // The previous field's detail can collapse one pass after focus moves.
                track_reflow: visible || focus_requested || shifted,
            },
        );
        shifted
    });
    if !visible && (displaced || focus_requested) {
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
