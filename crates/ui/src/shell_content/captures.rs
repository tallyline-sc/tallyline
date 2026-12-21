// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive capture status and explicit channel and time choices.

mod choice;
mod evidence;
mod navigation;
mod time;

pub(crate) use evidence::{saved_source, saved_version};

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::control_focus;
use crate::reference_views::{self, CHANNELS};
use egui::accesskit::{Live, Role};
use egui::{Button, Id, Response, Ui, UiBuilder};
use tallyline_capture::api::model::{
    CaptureOrigin, FolderAssignment, ImportedCapture, PendingReason,
};
use tallyline_egui::{self, Panel, Theme, TypeStyle};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::{Endpoint, ReferenceDataRefreshed};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};
use tallyline_workflows::api::CaptureQueue;

#[derive(Default)]
pub(crate) struct CapturePanel {
    queue: CaptureQueue,
    rejected: bool,
    index: usize,
    queue_button: Option<Id>,
    focused_navigation: Option<Id>,
    committed_trigger: Option<Id>,
    choices: choice::Choices,
    time_editor: Option<time::Editor>,
    review_time: Option<CaptureId>,
}

impl ShellState {
    pub(crate) fn remove_committed_captures(&mut self, ids: &[CaptureId], trigger: Id) {
        let panel = &mut self.captures;
        panel.committed_trigger = Some(trigger);
        let selected = panel.selected();
        let preceding = ids
            .iter()
            .filter_map(|&id| panel.queue.position(id))
            .filter(|&position| position < panel.index)
            .count();
        panel.queue.remove_committed(ids);
        panel.index = panel
            .index
            .saturating_sub(preceding)
            .min(panel.queue.entries().len().saturating_sub(1));
        panel.choices.reconcile(&panel.queue);
        if panel.selected() != selected {
            panel.time_editor = None;
            self.recovery = Default::default();
        }
        self.comparison = Default::default();
    }
}

impl CapturePanel {
    pub(crate) fn observe(&mut self, event: &ReferenceDataRefreshed) {
        if event.endpoint == Endpoint::GameVersions {
            self.rejected = self.queue.observe(event).is_err();
        }
    }

    pub(crate) fn selected(&self) -> Option<crate::capture_recovery::Target> {
        let FolderAssignment::Ready(ready) = self.queue.entries().nth(self.index)? else {
            return None;
        };
        Some(crate::capture_recovery::Target {
            id: ready.origin().id,
            channel: ready.channel(),
            environment: ready.environment(),
        })
    }

    pub(crate) fn queue(&self) -> &CaptureQueue {
        &self.queue
    }

    pub(crate) fn observation_rejected(&self) -> bool {
        self.rejected
    }

    pub(crate) fn reject_observation(&mut self) {
        self.rejected = true;
    }

    pub(crate) fn bind_queue_button(&mut self, button: Id) {
        self.queue_button = Some(button);
    }

    pub(crate) fn focus_queue(&self, ui: &Ui) {
        if let Some(menu) = self.queue_button {
            ui.memory_mut(|memory| memory.request_focus(menu));
        }
    }

    pub(crate) fn admit(&mut self, image: ImportedCapture) {
        self.queue.admit(image);
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        mapping: Result<&EnvironmentMapping, Message>,
    ) {
        if self.rejected {
            status(ui, catalogue.label(Message::QueueCaptureRejected));
        }
        let prior = [
            self.focused_navigation.take(),
            self.committed_trigger.take(),
        ]
        .into_iter()
        .flatten()
        .find(|&id| ui.memory(|memory| memory.has_focus(id)));
        let total = self.queue.entries().len();
        let Some(entry) = self.queue.entries().nth(self.index) else {
            if prior.is_some() {
                self.focus_queue(ui);
            }
            return;
        };
        let image = match &entry {
            FolderAssignment::Imported(waiting) => waiting.origin(),
            FolderAssignment::EnvironmentPending(pending) => pending.origin(),
            FolderAssignment::Ready(ready) => ready.origin(),
        };
        let mut card = ImageCard {
            image,
            number: self.index + 1,
            total,
            catalogue,
            choices: &self.choices,
            time_editor: &mut self.time_editor,
            review_time: self.review_time.take() == Some(image.id),
        };
        let navigation = navigation::Navigation::show(ui, catalogue, &self.queue, self.index);
        self.focused_navigation = navigation.retain_focus(ui, prior, self.queue_button);
        self.choices
            .show_latest_warning(ui, catalogue, theme, &self.queue);
        if let Some(selected) = card.show(ui, theme, &entry, mapping) {
            let choice = match selected {
                Selection::Channel(channel) => mapping.ok().and_then(|mapping| {
                    self.queue
                        .prepare_assignment(image.id, channel, mapping)
                        .ok()
                }),
                Selection::ReviewTime => {
                    self.choices.review_time(image.id);
                    self.review_time = Some(image.id);
                    crate::shell::wake_up(ui.ctx());
                    return;
                }
                Selection::Time(at) => self.queue.prepare_time(image.id, at),
            };
            let Some(choice) = choice else {
                status(ui, catalogue.label(Message::QueueCaptureChanged));
                return;
            };
            self.choices.begin(choice, self.index + 1);
            navigation.focus_neighbour(ui, self.queue_button);
            crate::shell::wake_up(ui.ctx());
        } else if let Some(index) = navigation.destination(ui, self.index, total) {
            self.time_editor = None;
            self.index = index;
            crate::shell::wake_up(ui.ctx());
        }
    }
}

enum Selection {
    Channel(GameEnvironment),
    Time(Timestamp),
    ReviewTime,
}

struct ImageCard<'a> {
    image: CaptureOrigin,
    number: usize,
    total: usize,
    catalogue: &'a Catalogue,
    choices: &'a choice::Choices,
    time_editor: &'a mut Option<time::Editor>,
    review_time: bool,
}

impl ImageCard<'_> {
    fn show(
        &mut self,
        ui: &mut Ui,
        theme: Theme,
        entry: &FolderAssignment<'_>,
        mapping: Result<&EnvironmentMapping, Message>,
    ) -> Option<Selection> {
        let title = self
            .catalogue
            .numbered(Message::QueueCaptureTitle, self.number);
        let mut selected = None;
        ui.scope_builder(
            UiBuilder::new()
                .scope_id(ui.make_persistent_id(("capture", self.image.id)))
                .accessibility_role(Role::Group)
                .accessibility_label(&title),
            |ui| {
                ui.add(Panel {
                    theme,
                    content: &mut |ui| {
                        ui.set_width(ui.available_width());
                        let position =
                            ui.heading(TypeStyle::HEADING_2.text(self.catalogue.page_position(
                                Message::QueueCapturePosition,
                                self.number,
                                self.total,
                            )));
                        ui.ctx().accesskit_node_builder(position.id, |node| {
                            node.set_live(Live::Polite)
                        });
                        evidence::show(ui, self.image.time, entry, self.catalogue, theme);
                        selected = self.assignment(ui, theme, entry, mapping);
                    },
                });
            },
        );
        selected
    }

    fn assignment(
        &mut self,
        ui: &mut Ui,
        theme: Theme,
        entry: &FolderAssignment<'_>,
        mapping: Result<&EnvironmentMapping, Message>,
    ) -> Option<Selection> {
        let catalogue = self.catalogue;
        match entry {
            FolderAssignment::Imported(_) => {
                status(ui, catalogue.label(Message::QueueCaptureWaiting));
                None
            }
            FolderAssignment::Ready(ready) => {
                status(
                    ui,
                    &catalogue.capture_ready(
                        reference_views::channel_name(ready.channel(), catalogue),
                        reference_views::environment_name(ready.environment(), catalogue),
                    ),
                );
                self.time_choice(
                    ui,
                    theme,
                    matches!(mapping, Err(Message::QueueCaptureChoiceExhausted)),
                )
            }
            FolderAssignment::EnvironmentPending(pending) => {
                if !self.choices.show(
                    ui,
                    catalogue,
                    theme,
                    self.image.id,
                    self.number,
                    choice::Subject::Channel,
                ) {
                    return None;
                }
                let reason = match pending.reason() {
                    PendingReason::UnknownFolder => {
                        catalogue.label(Message::QueueCaptureUnknown).to_owned()
                    }
                    PendingReason::AskEveryImage => {
                        catalogue.label(Message::QueueCaptureAsk).to_owned()
                    }
                    PendingReason::Conflict { folder, observed } => catalogue.capture_conflict(
                        reference_views::channel_name(folder, catalogue),
                        reference_views::channel_name(observed, catalogue),
                    ),
                };
                let hint = status(ui, &reason);
                let mapping = match mapping {
                    Ok(mapping) => mapping,
                    Err(reason) => {
                        status(ui, catalogue.label(reason));
                        return None;
                    }
                };
                let mut selected = None;
                for channel in CHANNELS {
                    let name = reference_views::channel_name(channel, catalogue);
                    let environment = mapping.environment(channel);
                    let target = reference_views::environment_name(environment, catalogue);
                    let label = catalogue.capture_choice(name, target, self.number);
                    let choice = ui
                        .scope_builder(
                            UiBuilder::new().scope_id(ui.make_persistent_id((
                                "capture-choice",
                                channel,
                                std::mem::discriminant(&environment),
                            ))),
                            |ui| ui.add(button(&label)),
                        )
                        .inner;
                    ui.ctx().accesskit_node_builder(choice.id, |node| {
                        node.push_described_by(hint.id.accesskit_id());
                    });
                    control_focus::retain(ui, &choice);
                    if choice.clicked() {
                        selected = Some(Selection::Channel(channel));
                    }
                }
                selected
            }
        }
    }
}

fn status(ui: &mut Ui, message: &str) -> Response {
    let response = ui.label(TypeStyle::BODY.text(message));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
    response
}

fn button(label: &str) -> Button<'static> {
    Button::new(tallyline_egui::button_text(label)).wrap()
}
