// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A local worksheet bound to the selected queue readings and name decisions.

use super::{Candidate, LastComparison};
use crate::api::model::BackgroundEvent;
use crate::api::{Catalogue, ShellState};
use crate::attachment_controls;
use crate::catalogue::Message;
use crate::group_evidence::{Evidence, Original};
use crate::group_inputs::Inputs;
use crate::group_review::QueueReview;
use crate::inspection_ticket::InspectionTicket;
use crate::shop_cards::ShopCards;
use egui::Ui;
use std::sync::Arc;
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::GroupingWindow;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::model::{CheckedShop, SelectedShop, ShopSource};

/// Selected queue readings for one local assessment without a report.
pub struct ShopGroupCheck {
    ticket: InspectionTicket,
    kept: Option<SelectedShop>,
    current: SelectedShop,
}

impl ShopGroupCheck {
    /// Identifies the request independently of its images and terminal.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.ticket
    }

    /// Combines the original card readings and prepares their catalogue hints.
    #[must_use]
    pub fn assess(self, now: Timestamp) -> BackgroundEvent {
        let pages: &[&SelectedShop] = match &self.kept {
            Some(kept) => &[kept, &self.current],
            None => &[&self.current],
        };
        let result = SelectedShop::worksheet(pages, GroupingWindow::default(), now)
            .and_then(|sheet| QueueReview::new(sheet, self.current.snapshot(), pages));
        BackgroundEvent::ShopGroupChecked {
            ticket: self.ticket,
            result: result.map(Box::new),
        }
    }
}

#[derive(Default)]
pub(super) enum GroupPreview {
    #[default]
    Idle,
    Queued(Box<ShopGroupCheck>),
    Waiting(InspectionTicket),
    Ready {
        review: Box<QueueReview>,
        visible: bool,
        ticket: InspectionTicket,
        inputs: Inputs,
        evidence: Box<Evidence>,
    },
    Unavailable,
}

struct Labels {
    open: Message,
    hide: Message,
    waiting: Message,
    unavailable: Message,
}

const SINGLE: Labels = Labels {
    open: Message::QueueSinglePreview,
    hide: Message::QueueSingleHide,
    waiting: Message::QueueSingleWaiting,
    unavailable: Message::QueueSingleUnavailable,
};

const COMBINED: Labels = Labels {
    open: Message::QueueGroupPreview,
    hide: Message::QueueGroupHide,
    waiting: Message::QueueGroupWaiting,
    unavailable: Message::QueueGroupUnavailable,
};

impl GroupPreview {
    pub(super) fn pending(&self) -> bool {
        matches!(self, Self::Queued(_) | Self::Waiting(_))
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: tallyline_egui::Theme,
        reviewer: Option<&ManualReviewer>,
        labels: &Labels,
    ) -> bool {
        let key = if matches!(self, Self::Ready { visible: true, .. }) {
            labels.hide
        } else {
            labels.open
        };
        let clicked = ui
            .push_id(labels.open, |ui| {
                crate::pending_action::clicked(ui, catalogue.label(key), self.pending(), &[])
            })
            .inner;
        match self {
            Self::Queued(_) | Self::Waiting(_) => {
                attachment_controls::status(ui, catalogue, labels.waiting);
            }
            Self::Ready {
                review,
                visible,
                ticket,
                inputs,
                evidence,
            } => {
                if clicked {
                    *visible = !*visible;
                    crate::shell::wake_up(ui.ctx());
                }
                if *visible {
                    ui.push_id(ticket.0, |ui| {
                        review.show(ui, catalogue, inputs, evidence, reviewer, theme)
                    });
                }
                return false;
            }
            Self::Unavailable => {
                attachment_controls::status(ui, catalogue, labels.unavailable);
            }
            Self::Idle => {}
        }
        clicked
    }
}

impl ShellState {
    fn current_comparison(&self) -> Option<(&LastComparison, Candidate<'_>)> {
        let last = self.comparison.last.as_ref()?;
        let candidate = self.candidate()?;
        last.matches(&candidate).then_some((last, candidate))
    }

    pub(crate) fn checking_shop_group(&self) -> bool {
        self.current_comparison()
            .is_some_and(|(last, _)| last.group.pending())
    }

    fn selected_shops(&self, ticket: InspectionTicket) -> Option<ShopGroupCheck> {
        let select = |source: ShopSource, checked: &Arc<CheckedShop>, cards: &ShopCards| {
            let selected =
                self.captures
                    .queue()
                    .select_shop(source.capture(), checked, source.terminal())?;
            if selected.source() != source {
                return None;
            }
            selected.with_choices(&cards.preview, Arc::clone(&cards.choices))
        };
        let (last, current) = self.current_comparison()?;
        let kept = match &last.pair {
            Some(pair) => {
                let kept = &pair.kept;
                Some(select(kept.source, &kept.checked, &kept.cards)?)
            }
            None => None,
        };
        Some(ShopGroupCheck {
            ticket,
            kept,
            current: select(current.source, current.checked, current.cards)?,
        })
    }

    pub(super) fn show_shop_group(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: tallyline_egui::Theme,
    ) {
        if self.current_comparison().is_none() {
            self.comparison.last = None;
            return;
        }
        let reviewer = self.shop_reviewer();
        let Some(last) = &mut self.comparison.last else {
            return;
        };
        let mut shop = self.recovery.form.as_mut().and_then(|form| {
            if let crate::panel_reading::PanelReading::Ready(Some(shop)) = &mut form.readings.shop {
                Some(shop)
            } else {
                None
            }
        });
        if let GroupPreview::Ready { evidence, .. } = &mut last.group
            && shop.as_ref().is_some_and(|shop| shop.has_selection())
        {
            evidence.reset();
        }
        let locked = matches!(&last.group, GroupPreview::Ready { ticket, .. } if self.ocr_save.locked(*ticket));
        let labels = if last.pair.is_some() {
            &COMBINED
        } else {
            &SINGLE
        };
        let requested = ui
            .add_enabled_ui(!locked, |ui| {
                last.group
                    .show(ui, catalogue, theme, reviewer.as_ref(), labels)
            })
            .inner;
        if let GroupPreview::Ready {
            evidence,
            visible: true,
            ..
        } = &last.group
            && evidence.active()
            && let Some(shop) = &mut shop
        {
            shop.clear_selection();
        }
        if !requested {
            self.show_ocr_save(ui, catalogue);
            return;
        }
        let next = match self
            .manual_mut()
            .inspector
            .sequence
            .next()
            .and_then(|ticket| self.selected_shops(ticket))
        {
            Some(request) => GroupPreview::Queued(Box::new(request)),
            None => GroupPreview::Unavailable,
        };
        if let Some(last) = &mut self.comparison.last {
            last.group = next;
        }
        crate::shell::wake_up(ui.ctx());
    }

    fn show_ocr_save(&mut self, ui: &mut Ui, catalogue: &Catalogue) {
        let Some(GroupPreview::Ready {
            review,
            inputs,
            ticket,
            visible: true,
            ..
        }) = self.comparison.last.as_ref().map(|last| &last.group)
        else {
            return;
        };
        let preview = *ticket;
        self.panel_space.select_preview(preview);
        if self.panel_space.needs_attention() {
            attachment_controls::status(ui, catalogue, Message::QueueSaveSpace);
        }
        let worksheet = review.worksheet();
        let pending = inputs.has_pending(worksheet);
        if pending {
            attachment_controls::status(ui, catalogue, Message::QueueSavePending);
        }
        if self.panel_check.pending() {
            attachment_controls::status(ui, catalogue, Message::MenuPanelWaiting);
        }
        let enabled = self.ready()
            && !self.busy()
            && !pending
            && !self.panel_space.needs_attention()
            && !self.panel_check.pending();
        if let Some(action) = self.ocr_save.clicked(ui, catalogue, preview, enabled) {
            let draft = worksheet.draft_evidence();
            let next = self.manual_mut().inspector.sequence.next();
            self.ocr_save.queue(preview, next, action, draft);
            crate::shell::wake_up(ui.ctx());
        }
    }

    /// Transfers a requested local save once while its preview is still current.
    pub fn take_ocr_save(&mut self) -> Option<Box<crate::ocr_save::OcrSaveRequest>> {
        let current = self
            .current_comparison()
            .and_then(|(last, _)| match last.group {
                GroupPreview::Ready {
                    visible: true,
                    ticket,
                    ..
                } => Some(ticket),
                GroupPreview::Idle
                | GroupPreview::Queued(_)
                | GroupPreview::Waiting(_)
                | GroupPreview::Ready { visible: false, .. }
                | GroupPreview::Unavailable => None,
            });
        let request = self.ocr_save.take(current)?;
        self.panel_check.invalidate();
        Some(request)
    }

    /// Transfers a requested comparison to the local worker at most once.
    pub fn take_shop_group_check(&mut self) -> Option<Box<ShopGroupCheck>> {
        self.current_comparison()?;
        let state = &mut self.comparison.last.as_mut()?.group;
        match std::mem::take(state) {
            GroupPreview::Queued(request) => {
                *state = GroupPreview::Waiting(request.ticket());
                Some(request)
            }
            other @ (GroupPreview::Idle
            | GroupPreview::Waiting(_)
            | GroupPreview::Ready { .. }
            | GroupPreview::Unavailable) => {
                *state = other;
                None
            }
        }
    }

    pub(crate) fn receive_shop_group(
        &mut self,
        ticket: InspectionTicket,
        result: Option<Box<QueueReview>>,
    ) {
        let Some((last, current)) = self.current_comparison() else {
            return;
        };
        if !matches!(last.group, GroupPreview::Waiting(current) if current == ticket) {
            return;
        }
        let next = match result {
            Some(review) => {
                let kept = last.pair.as_ref().map(|pair| Original {
                    source: pair.kept.source,
                    image: Arc::clone(&pair.kept.image),
                    preview: Arc::clone(&pair.kept.cards.preview),
                });
                let evidence = Evidence::new(
                    Original {
                        source: current.source,
                        image: Arc::clone(current.image),
                        preview: Arc::clone(&current.cards.preview),
                    },
                    kept,
                );
                GroupPreview::Ready {
                    review,
                    visible: true,
                    ticket,
                    inputs: Inputs::default(),
                    evidence: Box::new(evidence),
                }
            }
            None => GroupPreview::Unavailable,
        };
        if let Some(last) = &mut self.comparison.last {
            last.group = next;
        }
    }
}
