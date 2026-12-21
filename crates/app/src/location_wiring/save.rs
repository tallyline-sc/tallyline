// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local draft creation and joint page measurement on the serial image worker.

use crate::update_wiring::SystemClock;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tallyline_adapter_files::api::{self as files, PanelCopies};
use tallyline_adapter_platform::api as platform;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::OcrGrouping;
use tallyline_shared_kernel::api::model::ReportId;
use tallyline_ui::api::model::{InspectionTicket, OcrSaveAction, OcrSaveOutcome, OcrSaveRequest};
use tallyline_workflows::api::model::{
    OcrDraftError, OcrPage, PanelCopyFailure, PanelReserve, PanelSpace, PanelView,
};

pub(super) struct Save {
    data: PathBuf,
    store: SqliteReferenceCache,
    choice: Option<Choice>,
}

struct Choice {
    ticket: InspectionTicket,
    grouping: OcrGrouping,
    target: Option<ReportId>,
}

impl Save {
    pub(super) fn try_new(data: &Path) -> io::Result<Self> {
        let store =
            SqliteReferenceCache::open(data.join("tallyline.db")).map_err(io::Error::other)?;
        Ok(Self {
            data: data.to_owned(),
            store,
            choice: None,
        })
    }

    pub(super) fn order(
        &mut self,
        pair: &tallyline_workflows::api::model::OcrMergePreview,
        stop: &AtomicBool,
    ) -> Result<tallyline_workflows::api::model::OcrPageOrder, OcrDraftError> {
        use tallyline_workflows::api::OcrDraftStore;
        let [current, other] = self.store.open_ocr_pair(pair.current(), pair.other())?;
        pair.page_order(&current, &other, |page| read_panel(&self.data, stop, page))
    }

    pub(super) fn combine(
        &mut self,
        request: &tallyline_ui::api::model::OcrCombineRequest,
        stop: &AtomicBool,
    ) -> Result<(), OcrDraftError> {
        use tallyline_workflows::api::OcrDraftStore;
        self.store.merge_ocr(
            &request.plan,
            |page| read_panel(&self.data, stop, page),
            &SystemClock,
        )
    }

    pub(super) fn split(
        &mut self,
        request: &tallyline_ui::api::model::OcrSplitRequest,
        stop: &AtomicBool,
    ) -> Result<ReportId, OcrDraftError> {
        use tallyline_workflows::api::OcrDraftStore;
        self.store.split_ocr(
            &request.shown,
            request.keep,
            |page| read_panel(&self.data, stop, page),
            &SystemClock,
        )
    }

    pub(super) fn create(
        &mut self,
        request: &OcrSaveRequest,
        reserve: PanelReserve,
        stop: &AtomicBool,
    ) -> Result<OcrSaveOutcome, OcrDraftError> {
        use tallyline_shared_kernel::api::Clock;
        use tallyline_workflows::api::OcrDraftStore;

        let previous = self.choice.take();
        let mut copies = PanelCopies::new(
            self.data.join("panels"),
            reserve.bytes(),
            platform::available_local_bytes,
        )
        .map_err(OcrDraftError::Evidence)?;
        let staged = request
            .draft()
            .stage(&mut copies)
            .map_err(OcrDraftError::Evidence)?;
        check_reserve(&self.data, reserve).map_err(OcrDraftError::Evidence)?;
        if stop.load(Ordering::Acquire) {
            return Err(OcrDraftError::Unavailable);
        }
        let now = SystemClock.now();
        let result = match (request.action(), previous) {
            (OcrSaveAction::Create, _) => self
                .store
                .create_ocr(&staged, &copies, now)
                .map(OcrSaveOutcome::Created),
            (OcrSaveAction::Separate(ticket), Some(choice))
                if *ticket == choice.ticket && choice.target.is_none() =>
            {
                self.store
                    .create_separate_ocr(&staged, &copies, now, &choice.grouping)
                    .map(OcrSaveOutcome::Created)
            }
            (OcrSaveAction::Compare { ticket, target }, Some(mut choice))
                if *ticket == choice.ticket && choice.target.is_none() =>
            {
                self.store
                    .preview_ocr_join(&staged, &choice.grouping, *target)
                    .map(|plan| {
                        choice.ticket = request.ticket();
                        choice.target = Some(*target);
                        self.choice = Some(choice);
                        OcrSaveOutcome::Review(plan)
                    })
            }
            (OcrSaveAction::Join { ticket, plan }, Some(choice))
                if *ticket == choice.ticket && choice.target == Some(plan.pair().current()) =>
            {
                self.store
                    .join_ocr(
                        &staged,
                        &choice.grouping,
                        plan,
                        |page| read_panel(&self.data, stop, page),
                        &SystemClock,
                    )
                    .map(|()| OcrSaveOutcome::Joined(plan.pair().current()))
            }
            _ => Err(OcrDraftError::Grouping),
        };
        match result {
            Ok(outcome) => Ok(outcome),
            Err(OcrDraftError::Grouping) => {
                let grouping = self
                    .store
                    .ocr_grouping(&staged)?
                    .ok_or(OcrDraftError::Grouping)?;
                let reports = grouping.reports().collect();
                self.choice = Some(Choice {
                    ticket: request.ticket(),
                    grouping,
                    target: None,
                });
                Ok(OcrSaveOutcome::Choose(reports))
            }
            Err(error) => Err(error),
        }
    }
}

fn read_panel(
    data: &Path,
    stop: &AtomicBool,
    page: &OcrPage,
) -> Result<PanelView, PanelCopyFailure> {
    if stop.load(Ordering::Acquire) {
        return Err(PanelCopyFailure::Unavailable);
    }
    files::read_ocr_panels(data, page)
}

fn check_reserve(data: &Path, reserve: PanelReserve) -> Result<(), PanelCopyFailure> {
    match files::ocr_panel_space(data, reserve, 0, platform::available_local_bytes) {
        PanelSpace::Ready => Ok(()),
        PanelSpace::Low => Err(PanelCopyFailure::LowSpace { write_bytes: 0 }),
        PanelSpace::Unknown => Err(PanelCopyFailure::SpaceUnknown { write_bytes: 0 }),
    }
}
