// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Revision-bound copy offers for the queue owner.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;
use tallyline_adapter_files::api::ManualWorkingCopies;
use tallyline_adapter_files::api::model::CropCheck;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{JobId, SubmissionJob};
use tallyline_workflows::api::ResolutionDraftStore;

const RECHECK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct CopySources {
    available: BTreeMap<JobId, u64>,
    pending: VecDeque<Probe>,
}

struct Probe {
    id: JobId,
    revision: u64,
    checked: Option<Timestamp>,
    check: CropCheck,
}

impl Probe {
    fn new(job: &SubmissionJob) -> Self {
        Self {
            id: job.id(),
            revision: job.revision(),
            checked: None,
            check: CropCheck::default(),
        }
    }

    fn due(&self, now: Timestamp) -> bool {
        self.checked.is_none_or(|last| {
            now < last || last.checked_add(RECHECK).is_some_and(|next| next <= now)
        })
    }
}

impl CopySources {
    pub(super) fn new(jobs: &[SubmissionJob]) -> Self {
        Self {
            available: BTreeMap::new(),
            pending: jobs
                .iter()
                .filter(|job| job.can_offer_copy())
                .map(Probe::new)
                .collect(),
        }
    }

    pub(super) fn update(&mut self, job: &SubmissionJob) {
        self.available.remove(&job.id());
        self.pending.retain(|probe| probe.id != job.id());
        if job.can_offer_copy() {
            self.pending.push_front(Probe::new(job));
        }
    }

    pub(super) fn invalidate(&mut self, id: JobId) {
        self.available.remove(&id);
        if let Some(probe) = self.pending.iter_mut().find(|probe| probe.id == id) {
            probe.check = CropCheck::default();
        }
    }

    pub(super) fn available(&self) -> &BTreeMap<JobId, u64> {
        &self.available
    }

    pub(super) fn refresh(
        &mut self,
        store: &mut impl ResolutionDraftStore,
        copies: Option<&ManualWorkingCopies>,
        now: Timestamp,
    ) -> bool {
        let Some(mut probe) = self.pending.pop_front_if(|probe| probe.due(now)) else {
            return false;
        };
        probe.checked = Some(now);
        let valid = match store.copy_attachment(probe.id, probe.revision) {
            Ok(None) => true,
            Ok(Some(attachment)) => copies
                .is_some_and(|store| store.check_crop(attachment, now, &mut probe.check).is_ok()),
            Err(_) => {
                probe.check = CropCheck::default();
                false
            }
        };
        let changed = if valid {
            self.available.insert(probe.id, probe.revision) != Some(probe.revision)
        } else {
            self.available.remove(&probe.id).is_some()
        };
        self.pending.push_back(probe);
        changed
    }
}
