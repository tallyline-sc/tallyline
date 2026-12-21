// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bound one worker reply to the request that admitted it.

use std::path::PathBuf;
use tallyline_adapter_storage::api::model::ReviewSource;
use tallyline_ui::api::model::{
    BackgroundEvent, CaptureInspection, CaptureRequest, CaptureReviewFailure, InspectionTicket,
    LocationCheck, OcrPanelRequest, OcrSaveRequest, ShopCheck, ShopGroupCheck, ShopTerminalCheck,
};
use tallyline_workflows::api::model::{LocationHints, OcrDraftError, OcrPage, PanelReserve};

pub(crate) enum Inspection {
    PanelUsage(PathBuf),
    Selector(LocationCheck),
    Shop(ShopCheck),
    Terminals(ShopTerminalCheck),
    Order(tallyline_ui::api::model::OcrOrderRequest),
    Split(tallyline_ui::api::model::OcrSplitRequest),
    Combine(tallyline_ui::api::model::OcrCombineRequest),
    Compare(Box<tallyline_ui::api::model::OcrComparison>),
    Group(Box<ShopGroupCheck>),
    Save {
        request: Box<OcrSaveRequest>,
        reserve: PanelReserve,
    },
    Panels {
        request: OcrPanelRequest,
        data: PathBuf,
        page: Box<OcrPage>,
    },
    Capture {
        file: ReviewSource,
        request: CaptureRequest,
    },
}

#[derive(Clone, Copy)]
pub(super) enum Pending {
    PanelUsage,
    Selector(InspectionTicket),
    Shop(InspectionTicket),
    Terminals(InspectionTicket),
    Order(InspectionTicket),
    Split(InspectionTicket),
    Combine(InspectionTicket),
    Compare(InspectionTicket),
    Group(InspectionTicket),
    Save(InspectionTicket),
    Capture(InspectionTicket),
    Panels(OcrPanelRequest),
}

impl Pending {
    pub(super) fn unavailable(self) -> BackgroundEvent {
        match self {
            Self::PanelUsage => BackgroundEvent::PanelUsageChecked(Err(
                tallyline_workflows::api::model::PanelCopyFailure::Unavailable,
            )),
            Self::Selector(ticket) => BackgroundEvent::LocationChecked {
                ticket,
                hints: LocationHints::Unavailable,
            },
            Self::Shop(ticket) => BackgroundEvent::ShopChecked { ticket, rows: None },
            Self::Combine(ticket) => BackgroundEvent::OcrCombined {
                ticket,
                result: Err(OcrDraftError::Unavailable),
            },
            Self::Split(ticket) => BackgroundEvent::OcrSplit {
                ticket,
                result: Err(OcrDraftError::Unavailable),
            },
            Self::Order(ticket) => BackgroundEvent::OcrPagesOrdered {
                ticket,
                result: Err(OcrDraftError::Unavailable),
            },
            Self::Compare(ticket) => BackgroundEvent::OcrCompared {
                ticket,
                result: None,
            },
            Self::Group(ticket) => BackgroundEvent::ShopGroupChecked {
                ticket,
                result: None,
            },
            Self::Save(ticket) => BackgroundEvent::OcrSaved {
                ticket,
                result: Err(OcrDraftError::Unavailable),
            },
            Self::Terminals(ticket) => BackgroundEvent::ShopTerminalsChecked {
                ticket,
                result: Err(tallyline_workflows::api::model::ShopTerminalRefusal::Unavailable),
            },
            Self::Panels(request) => BackgroundEvent::OcrPanelsOpened {
                request,
                result: Err(OcrDraftError::Unavailable),
            },
            Self::Capture(ticket) => BackgroundEvent::CaptureReviewed {
                ticket,
                result: Err(CaptureReviewFailure::Unavailable),
            },
        }
    }
}

impl Inspection {
    pub(super) fn pending(&self) -> Pending {
        match self {
            Self::PanelUsage(_) => Pending::PanelUsage,
            Self::Selector(check) => Pending::Selector(check.ticket()),
            Self::Shop(check) => Pending::Shop(check.ticket()),
            Self::Terminals(check) => Pending::Terminals(check.ticket()),
            Self::Order(order) => Pending::Order(order.ticket),
            Self::Split(split) => Pending::Split(split.ticket),
            Self::Combine(combine) => Pending::Combine(combine.ticket),
            Self::Compare(check) => Pending::Compare(check.ticket()),
            Self::Group(check) => Pending::Group(check.ticket()),
            Self::Save { request, .. } => Pending::Save(request.ticket()),
            Self::Panels { request, .. } => Pending::Panels(*request),
            Self::Capture { request, .. } => Pending::Capture(request.ticket),
        }
    }

    pub(super) fn needs_reader(&self) -> bool {
        match self {
            Self::Selector(_) | Self::Shop(_) => true,
            Self::Terminals(_)
            | Self::Order(_)
            | Self::Split(_)
            | Self::Combine(_)
            | Self::Compare(_)
            | Self::Group(_)
            | Self::Save { .. }
            | Self::Panels { .. }
            | Self::PanelUsage(_) => false,
            Self::Capture { request, .. } => {
                matches!(request.operation, CaptureInspection::Locate)
            }
        }
    }
}
