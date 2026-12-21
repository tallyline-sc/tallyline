// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deviation counts and keyboard traversal for selected amounts.

use crate::api::Catalogue;
use crate::api::model::ReviewDirection;
use crate::catalogue::Message;
use crate::group_evidence::Field;
use egui::{Event, Id, Key, Modifiers, Ui};
use tallyline_reporting::api::model::Deviation;
use tallyline_shared_kernel::api::model::CommodityId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target(pub(crate) CommodityId, pub(crate) Field);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Amount(Target),
    Status(CommodityId),
    Sizes(CommodityId),
}

#[derive(Default)]
pub(crate) struct Coverage {
    pub(crate) other_compared: bool,
    pub(crate) compared: usize,
    missing: usize,
    inconclusive: usize,
    unset: usize,
}

impl Coverage {
    fn record<T>(
        &mut self,
        value: Option<T>,
        classify: impl FnOnce(T) -> Option<Deviation>,
    ) -> Option<Deviation> {
        let Some(value) = value else {
            self.unset += 1;
            return None;
        };
        let level = classify(value);
        match level {
            Some(Deviation::Equal | Deviation::Minor | Deviation::Major) => self.compared += 1,
            Some(Deviation::NoReference) => self.missing += 1,
            None => self.inconclusive += 1,
        }
        level
    }

    pub(crate) fn show(&self, ui: &mut Ui, catalogue: &Catalogue) {
        let text =
            catalogue.ocr_coverage(self.compared, self.missing, self.inconclusive, self.unset);
        let label = ui.label(text);
        ui.ctx().accesskit_node_builder(label.id, |node| {
            node.set_live(egui::accesskit::Live::Polite)
        });
    }
}

#[derive(Default)]
pub(crate) struct Overview {
    major: usize,
    targets: Vec<Stop>,
    focused: Option<(Id, Stop)>,
    jump: Option<Stop>,
    current: Option<Stop>,
    editing: bool,
}

impl Overview {
    pub(crate) fn start(&mut self, ui: &Ui) {
        self.major = 0;
        self.targets.clear();
        self.track_focus(ui);
    }

    fn track_focus(&mut self, ui: &Ui) {
        self.jump = None;
        self.editing = false;
        self.current = self
            .focused
            .and_then(|(id, field)| ui.memory(|memory| memory.has_focus(id)).then_some(field));
    }

    pub(crate) fn pending(&mut self, field: Target) {
        self.editing |= self.current == Some(Stop::Amount(field));
    }

    pub(crate) fn include(&mut self, field: Target, deviation: Option<Deviation>) {
        self.include_stop(Stop::Amount(field), deviation);
    }

    fn include_stop(&mut self, stop: Stop, deviation: Option<Deviation>) {
        match deviation {
            Some(Deviation::Major) => {
                self.major += 1;
                self.targets.push(stop);
            }
            Some(Deviation::Minor) => self.targets.push(stop),
            Some(Deviation::Equal | Deviation::NoReference) | None => {}
        }
    }

    pub(crate) fn index_saved(
        &mut self,
        order: &[CommodityId],
        values: &std::collections::BTreeMap<
            CommodityId,
            tallyline_workflows::api::model::ShopComparison,
        >,
    ) -> Coverage {
        *self = Self::default();
        let mut coverage = Coverage::default();
        for &id in order {
            let row = values.get(&id);
            let price = row.and_then(|comparison| comparison.price());
            let stock = row.and_then(|comparison| comparison.stock());
            self.include(
                Target(id, Field::Price),
                coverage.record(price, |value| value.deviation()),
            );
            self.include(
                Target(id, Field::Stock),
                coverage.record(stock, |value| value.deviation()),
            );
            if let Some(status) = row.and_then(|value| value.status()) {
                coverage.other_compared |= status.deviation() != Deviation::NoReference;
                self.include_stop(Stop::Status(id), Some(status.deviation()));
            }
            if let Some(level) = row.and_then(|value| value.sizes()) {
                coverage.other_compared |= level != Deviation::NoReference;
                if level == Deviation::Minor {
                    self.targets.push(Stop::Sizes(id));
                }
            }
        }
        coverage
    }

    pub(crate) fn saved(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        order: &[CommodityId],
    ) -> Option<usize> {
        self.track_focus(ui);
        if self.targets.is_empty() {
            ui.label(catalogue.working_deviations(0, 0));
        }
        self.controls(ui, catalogue);
        let (Stop::Amount(Target(commodity, _)) | Stop::Status(commodity) | Stop::Sizes(commodity)) =
            self.jump?;
        order.iter().position(|&id| id == commodity)
    }

    pub(crate) fn controls(&mut self, ui: &mut Ui, catalogue: &Catalogue) {
        if self.targets.is_empty() {
            return;
        }
        let label =
            ui.label(catalogue.working_deviations(self.major, self.targets.len() - self.major));
        ui.ctx().accesskit_node_builder(label.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
        });
        let step = ui
            .horizontal_wrapped(|ui| {
                let mut action = None;
                for (key, direction) in [
                    (Message::ReviewPreviousDeviation, ReviewDirection::Previous),
                    (Message::ReviewNextDeviation, ReviewDirection::Next),
                ] {
                    let button =
                        egui::Button::new(tallyline_egui::button_text(catalogue.label(key))).wrap();
                    let response = ui.add_enabled(!self.editing, button);
                    crate::control_focus::retain(ui, &response);
                    if response.clicked() {
                        action = Some(direction);
                    }
                }
                action
            })
            .inner;
        if let Some(direction) = step {
            self.jump = direction.adjacent(&self.targets, self.focused.map(|(_, field)| field));
        } else if !self.editing
            && let Some(direction) = shortcut(ui)
        {
            self.jump = direction.adjacent(&self.targets, self.current);
        }
    }

    pub(crate) fn visit(&mut self, response: &egui::Response, field: Target) -> bool {
        self.visit_stop(response, Stop::Amount(field))
    }

    pub(crate) fn visit_status(&mut self, response: &egui::Response, id: CommodityId) -> bool {
        self.visit_stop(response, Stop::Status(id))
    }

    pub(crate) fn visit_sizes(&mut self, response: &egui::Response, id: CommodityId) {
        self.visit_stop(response, Stop::Sizes(id));
    }

    fn visit_stop(&mut self, response: &egui::Response, field: Stop) -> bool {
        let requested = self.jump == Some(field);
        if requested {
            response.request_focus();
            self.jump = None;
        }
        if response.has_focus() {
            self.focused = Some((response.id, field));
        }
        requested
    }
}

fn shortcut(ui: &Ui) -> Option<ReviewDirection> {
    if !ui.is_enabled()
        || !ui.memory(|memory| memory.allows_interaction(ui.layer_id()))
        || egui::Popup::is_any_open(ui.ctx())
    {
        return None;
    }
    ui.input_mut(|input| {
        if !input.focused || input.events.iter().any(changes_input) {
            return None;
        }
        let (index, direction) = input.events.iter().enumerate().find_map(|(index, event)| {
            let Event::Key {
                key: Key::F8,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return None;
            };
            match *modifiers {
                Modifiers::NONE => Some((index, ReviewDirection::Next)),
                Modifiers::SHIFT => Some((index, ReviewDirection::Previous)),
                _ => None,
            }
        })?;
        input.events.remove(index);
        Some(direction)
    })
}

fn changes_input(event: &Event) -> bool {
    match event {
        Event::Text(_)
        | Event::Paste(_)
        | Event::Cut
        | Event::Ime(_)
        | Event::MiddleClickPaste { .. }
        | Event::AccessKitActionRequest(_)
        | Event::PointerButton { pressed: true, .. } => true,
        Event::Key {
            key, pressed: true, ..
        } => *key != Key::F8,
        Event::Copy
        | Event::PasteImage(_)
        | Event::Key { pressed: false, .. }
        | Event::ModifiersChanged(_)
        | Event::PointerMoved(_)
        | Event::MouseMoved(_)
        | Event::PointerButton { pressed: false, .. }
        | Event::PointerGone
        | Event::Zoom(_)
        | Event::Rotate(_)
        | Event::Touch { .. }
        | Event::MouseWheel { .. }
        | Event::WindowFocused(_) => false,
    }
}

pub(crate) fn reveal(ui: &Ui, field: &egui::Response) {
    let details = ui.min_rect();
    let mut labelled = field.rect;
    labelled.min.y = details.top();
    let target = [details, labelled]
        .into_iter()
        .find(|rect| rect.height() <= ui.clip_rect().height())
        .unwrap_or(field.rect);
    if !ui.clip_rect().contains_rect(target) {
        ui.scroll_to_rect_animation(
            target,
            Some(egui::Align::Center),
            egui::style::ScrollAnimation::none(),
        );
    }
}
