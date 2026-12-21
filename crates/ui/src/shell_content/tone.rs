// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive per-source advice without exposing private paths.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::control_focus;
use egui::accesskit::{Live, Role};
use egui::{Button, Id, Ui, UiBuilder};
use std::collections::{HashMap, HashSet};
use tallyline_egui::{Panel, Theme, TypeStyle};
use tallyline_shared_kernel::api::model::FolderLocation;
use tallyline_workflows::api::model::{ToneNotice, ToneSource};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum SourceLabel {
    Folder(usize),
    Drop,
    Clipboard,
}

#[derive(Default)]
pub(crate) struct TonePanel {
    visible: Vec<(SourceLabel, ToneNotice)>,
    hidden: HashSet<SourceLabel>,
    folders: HashMap<FolderLocation, usize>,
    focused: Option<(Id, SourceLabel)>,
    queue_button: Option<Id>,
}

impl TonePanel {
    pub(crate) fn receive(&mut self, notices: Vec<(ToneSource, ToneNotice)>) {
        let mut seen = HashSet::new();
        self.visible.clear();
        for (source, notice) in notices {
            let label = match source {
                ToneSource::Folder(location) => {
                    let next = self.folders.len() + 1;
                    SourceLabel::Folder(*self.folders.entry(location).or_insert(next))
                }
                ToneSource::Drop => SourceLabel::Drop,
                ToneSource::Clipboard => SourceLabel::Clipboard,
            };
            if !self.hidden.contains(&label) && seen.insert(label) {
                self.visible.push((label, notice));
            }
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, catalogue: &Catalogue, theme: Theme) {
        let previous = self.focused.take();
        let mut dismissal = None;
        for (index, &(source, notice)) in self.visible.iter().enumerate() {
            let Some(button) = source.show(ui, catalogue, theme, notice) else {
                continue;
            };
            if let Some((id, target)) = previous
                && source == target
                && id != button.id
                && ui.memory(|memory| memory.has_focus(id))
            {
                button.request_focus();
            }
            control_focus::retain(ui, &button);
            if button.has_focus() {
                self.focused = Some((button.id, source));
            }
            if button.clicked() {
                dismissal = Some(index);
            }
        }
        if let Some(index) = dismissal {
            let (source, _) = self.visible.remove(index);
            self.hidden.insert(source);
            if let Some((id, current)) = self.focused
                && current == source
                && let Some((next, _)) = self.visible.get(index).or_else(|| self.visible.last())
            {
                self.focused = Some((id, *next));
            }
            ui.ctx().request_repaint();
        }
        if let Some((id, source)) = self.focused.or(previous)
            && !self.visible.iter().any(|(label, _)| *label == source)
            && let Some(queue) = self.queue_button
            && ui.memory(|memory| memory.has_focus(id))
        {
            ui.memory_mut(|memory| memory.request_focus(queue));
            self.focused = None;
        }
    }

    pub(crate) fn bind_queue_button(&mut self, button: Id) {
        self.queue_button = Some(button);
    }
}

impl SourceLabel {
    fn show(
        self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        notice: ToneNotice,
    ) -> Option<egui::Response> {
        let (title, hide) = match self {
            SourceLabel::Folder(number) => (
                catalogue.numbered(Message::QueueToneFolder, number),
                catalogue.numbered(Message::QueueToneHideFolder, number),
            ),
            SourceLabel::Clipboard => (
                catalogue.label(Message::QueueToneClipboard).to_owned(),
                catalogue.label(Message::QueueToneHideClipboard).to_owned(),
            ),
            SourceLabel::Drop => (
                catalogue.label(Message::QueueToneDrop).to_owned(),
                catalogue.label(Message::QueueToneHideDrop).to_owned(),
            ),
        };
        let message = match notice {
            ToneNotice::LowContrast => Message::QueueToneLow,
            ToneNotice::ClippedHighlights => Message::QueueToneClipped,
            ToneNotice::Both => Message::QueueToneBoth,
        };
        let mut action = None;
        ui.scope_builder(
            UiBuilder::new()
                .scope_id(ui.make_persistent_id(("tone-notice", self)))
                .accessibility_role(Role::Group)
                .accessibility_label(&title),
            |ui| {
                ui.add(Panel {
                    theme,
                    content: &mut |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading(TypeStyle::HEADING_2.text(&title));
                        let hint = ui.label(TypeStyle::BODY.text(catalogue.label(message)));
                        ui.ctx().accesskit_node_builder(hint.id, |node| {
                            node.set_value(catalogue.tone_announcement(&title, message));
                            node.set_live(Live::Polite);
                        });
                        ui.label(TypeStyle::BODY.text(catalogue.label(Message::QueueToneCauses)));
                        let button = ui.add(Button::new(tallyline_egui::button_text(&hide)).wrap());
                        ui.ctx().accesskit_node_builder(button.id, |node| {
                            node.push_described_by(hint.id.accesskit_id())
                        });
                        action = Some(button);
                    },
                });
            },
        );
        action
    }
}
