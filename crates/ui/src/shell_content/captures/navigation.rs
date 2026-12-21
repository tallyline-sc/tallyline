// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard navigation in admission order and between outstanding channel choices.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Id, Response, Ui, UiBuilder};
use tallyline_workflows::api::CaptureQueue;

pub(super) struct Navigation {
    previous: Response,
    next: Response,
    jump: Option<(Response, usize)>,
}

impl Navigation {
    pub(super) fn show(
        ui: &mut Ui,
        catalogue: &Catalogue,
        queue: &CaptureQueue,
        index: usize,
    ) -> Self {
        ui.scope_builder(
            UiBuilder::new().scope_id(ui.make_persistent_id("capture-navigation")),
            |ui| {
                let previous = ui.add_enabled(
                    index > 0,
                    super::button(catalogue.label(Message::QueueCapturePrevious)),
                );
                let next = ui.add_enabled(
                    index + 1 < queue.entries().len(),
                    super::button(catalogue.label(Message::QueueCaptureNext)),
                );
                control_focus::retain(ui, &previous);
                control_focus::retain(ui, &next);
                let jump = pending_channel(ui, catalogue, queue, index);
                Self {
                    previous,
                    next,
                    jump,
                }
            },
        )
        .inner
    }

    pub(super) fn retain_focus(&self, ui: &Ui, prior: Option<Id>, menu: Option<Id>) -> Option<Id> {
        let controls = || {
            [&self.previous, &self.next]
                .into_iter()
                .chain(self.jump.as_ref().map(|(response, _)| response))
                .filter(|response| response.enabled())
        };
        if let Some(id) = prior
            && !controls().any(|response| response.id == id)
            && ui.memory(|memory| memory.focused().is_none_or(|current| current == id))
        {
            self.focus_neighbour(ui, menu);
        }
        controls()
            .find(|response| response.has_focus())
            .map(|response| response.id)
    }

    pub(super) fn focus_neighbour(&self, ui: &Ui, menu: Option<Id>) {
        if self.next.enabled() {
            focus(ui, &self.next);
        } else if self.previous.enabled() {
            focus(ui, &self.previous);
        } else if let Some(menu) = menu {
            ui.memory_mut(|memory| memory.request_focus(menu));
        }
    }

    pub(super) fn destination(&self, ui: &Ui, index: usize, total: usize) -> Option<usize> {
        if crate::pending_action::repeated_activation(ui) {
            return None;
        }
        if self.previous.clicked() {
            if index == 1 {
                focus(ui, &self.next);
            }
            return index.checked_sub(1);
        }
        if self.next.clicked() {
            if index + 2 == total {
                focus(ui, &self.previous);
            }
            return Some(index + 1);
        }
        self.jump
            .as_ref()
            .and_then(|(jump, target)| jump.clicked().then_some(*target))
    }
}

fn pending_channel(
    ui: &mut Ui,
    catalogue: &Catalogue,
    queue: &CaptureQueue,
    index: usize,
) -> Option<(Response, usize)> {
    let count = queue.pending_image_count();
    if count == 0 {
        return None;
    }
    let summary = super::status(ui, &catalogue.pending_images(count));
    let target = queue.next_pending_image_index(index)?;
    let jump = ui.add(super::button(
        catalogue.label(Message::QueueCaptureNextPending),
    ));
    ui.ctx().accesskit_node_builder(jump.id, |node| {
        node.push_described_by(summary.id.accesskit_id());
    });
    control_focus::retain_labelled(ui, &jump, &summary);
    Some((jump, target))
}

fn focus(ui: &Ui, response: &Response) {
    response.request_focus();
    ui.scroll_to_rect_animation(response.rect, None, egui::style::ScrollAnimation::none());
}
