// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard paging with stable focus and spoken positions.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::{attachment_controls, control_focus};
use egui::{Ui, accesskit};
use tallyline_egui::TypeStyle;

#[derive(Default)]
pub(crate) struct Cursor {
    pub(crate) index: usize,
    pub(crate) focus: Option<Message>,
}

pub(crate) struct Navigation {
    back: Message,
    next: Message,
    position: Message,
}

pub(crate) const LIST: Navigation = Navigation {
    back: Message::HomeOcrPrevious,
    next: Message::HomeOcrNext,
    position: Message::HomeOcrPage,
};

pub(crate) const CANDIDATES: Navigation = Navigation {
    back: Message::HomeOcrMergePrevious,
    next: Message::HomeOcrMergeNext,
    position: Message::HomeOcrMergeCandidate,
};

pub(crate) const SPLIT: Navigation = Navigation {
    back: Message::HomeOcrSplitLess,
    next: Message::HomeOcrSplitMore,
    position: Message::HomeOcrSplitPosition,
};

pub(crate) const ORDER: Navigation = Navigation {
    back: Message::HomeOcrOrderBack,
    next: Message::HomeOcrOrderNext,
    position: Message::HomeOcrOrderPosition,
};

pub(crate) const DIFFERENCES: Navigation = Navigation {
    back: Message::HomeOcrMergeBack,
    next: Message::HomeOcrMergeForward,
    position: Message::HomeOcrMergePosition,
};

pub(crate) const FINDINGS: Navigation = Navigation {
    back: Message::HomeOcrPreviousFindings,
    next: Message::HomeOcrNextFindings,
    position: Message::HomeOcrFindingPage,
};

pub(crate) const SOURCES: Navigation = Navigation {
    back: Message::HomeOcrPreviousSource,
    next: Message::HomeOcrNextSource,
    position: Message::HomeOcrSourcePosition,
};

pub(crate) const ROWS: Navigation = Navigation {
    back: Message::HomeOcrPreviousRow,
    next: Message::HomeOcrNextRow,
    position: Message::HomeOcrRow,
};

pub(crate) const CARDS: Navigation = Navigation {
    back: Message::HomeOcrPreviousCard,
    next: Message::HomeOcrNextCard,
    position: Message::HomeOcrCardPosition,
};

pub(crate) fn navigation(
    ui: &mut Ui,
    catalogue: &Catalogue,
    cursor: &mut Cursor,
    total: usize,
    keys: Navigation,
) -> bool {
    if total < 2 {
        return false;
    }
    let page = &mut cursor.index;
    let before = *page;
    let focus = cursor.focus.take();
    ui.horizontal_wrapped(|ui| {
        let back = attachment_controls::button(ui, catalogue, keys.back, keys.back, *page > 0);
        let next =
            attachment_controls::button(ui, catalogue, keys.next, keys.next, *page + 1 < total);
        for (key, button) in [(keys.back, &back), (keys.next, &next)] {
            if focus == Some(key) && button.enabled() {
                button.request_focus();
                control_focus::reveal(ui, button);
            }
        }
        if back.clicked() {
            *page = page.saturating_sub(1);
            if *page == 0 && back.has_focus() {
                cursor.focus = Some(keys.next);
            }
        } else if next.clicked() {
            *page += 1;
            if *page + 1 == total && next.has_focus() {
                cursor.focus = Some(keys.back);
            }
        }
    });
    if *page != before {
        ui.ctx().request_repaint();
    }
    let position = catalogue.page_position(keys.position, *page + 1, total);
    let label = ui.label(TypeStyle::BODY.text(position));
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(accesskit::Live::Polite));
    *page != before
}
