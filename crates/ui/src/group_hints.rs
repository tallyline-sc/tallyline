// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared presentation of source coverage and catalogue discrepancies.

use crate::api::Catalogue;
use crate::catalogue::Message;
use std::collections::{HashMap, HashSet};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId};
use tallyline_workflows::api::model::{
    CatalogueComparison, OcrFindings, ScrollCoverage, ScrollGap, UnlistedCommodity,
};

#[derive(Debug)]
pub(crate) enum Hint<T> {
    Image(usize, usize),
    Status(Message),
    Edge(Message, usize),
    Gap(usize, usize),
    Commodity(Message, T),
}

impl<T> Hint<T> {
    pub(crate) fn show(
        &self,
        ui: &mut egui::Ui,
        catalogue: &Catalogue,
        label: impl FnOnce(Message, &T) -> String,
    ) {
        match self {
            Hint::Image(page, image) => {
                ui.label(catalogue.gap(Message::QueueGroupImage, *page, *image))
            }
            Hint::Status(message) => ui.label(catalogue.label(*message)),
            Hint::Edge(message, number) => ui.label(catalogue.numbered(*message, *number)),
            Hint::Gap(first, second) => {
                ui.label(catalogue.gap(Message::ReviewGroupBetween, *first, *second))
            }
            Hint::Commodity(message, value) => ui.label(label(*message, value)),
        };
    }
}

pub(crate) fn add<T>(
    hints: &mut Vec<Hint<T>>,
    findings: &OcrFindings,
    entered: &HashSet<CommodityId>,
    label: impl Fn(CommodityId) -> T,
    unavailable: Option<Message>,
) {
    if findings.names.clipped {
        hints.push(Hint::Status(Message::ReviewGroupClipped));
    }
    if findings.names.unbounded {
        hints.push(Hint::Status(Message::ReviewGroupUnbounded));
    }
    if findings.names.ambiguous {
        hints.push(Hint::Status(Message::ReviewGroupAmbiguous));
    }

    let good = |message, id| Hint::Commodity(message, label(id));
    for &id in &findings.partial_only {
        hints.push(good(Message::ReviewGroupPartial, id));
    }
    for &id in &findings.repeated_cards {
        hints.push(good(Message::ReviewGroupRepeated, id));
    }
    let unlisted = match &findings.catalogue {
        CatalogueComparison::Compared {
            unobserved,
            unlisted,
        } => {
            for &id in unobserved {
                let message = if entered.contains(&id) {
                    Message::ReviewGroupEntered
                } else {
                    Message::ReviewGroupUnobserved
                };
                hints.push(good(message, id));
            }
            unlisted
        }
        CatalogueComparison::EmptySide { unlisted } => {
            hints.push(Hint::Status(Message::ReviewGroupEmpty));
            unlisted
        }
        CatalogueComparison::NoReference
        | CatalogueComparison::LimitExceeded
        | CatalogueComparison::SideConflict => {
            if let Some(message) = unavailable {
                hints.push(Hint::Status(message));
            }
            return;
        }
    };
    for finding in unlisted {
        hints.push(good(reason(*finding), finding.commodity()));
    }
}

pub(crate) fn reason(finding: UnlistedCommodity) -> Message {
    match finding {
        UnlistedCommodity::UnexpectedCommodity(_) => Message::ReviewGroupUnexpected,
        UnlistedCommodity::InconsistentSide(_) => Message::ReviewGroupOpposite,
        UnlistedCommodity::UnverifiedSide(_) => Message::ReviewGroupUnverified,
    }
}

pub(crate) fn coverage<T>(
    findings: &OcrFindings,
    pages: impl Iterator<Item = CaptureId>,
) -> Option<Vec<Hint<T>>> {
    match &findings.scroll {
        ScrollCoverage::Unknown => Some(vec![Hint::Status(Message::ReviewGroupUnknown)]),
        ScrollCoverage::Complete => Some(vec![Hint::Status(if findings.full_coverage {
            Message::ReviewGroupFull
        } else {
            Message::ReviewGroupSections
        })]),
        ScrollCoverage::Gaps(gaps) => {
            let positions: HashMap<_, _> = pages
                .enumerate()
                .map(|(index, id)| (id, index + 1))
                .collect();
            gaps.iter()
                .map(|gap| gap_hint(gap, |id| positions.get(&id).copied()))
                .collect()
        }
    }
}

pub(crate) fn gap_hint<T>(
    gap: &ScrollGap,
    position: impl Fn(CaptureId) -> Option<usize>,
) -> Option<Hint<T>> {
    Some(match *gap {
        ScrollGap::Before(page) => Hint::Edge(Message::ReviewGroupBefore, position(page)?),
        ScrollGap::After(page) => Hint::Edge(Message::ReviewGroupAfter, position(page)?),
        ScrollGap::Between(first, second) => Hint::Gap(position(first)?, position(second)?),
    })
}
