// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual application behaviour at its public persistence and reference boundaries.

pub mod catalogue;
pub use catalogue::{Fixed, key, snapshot};

use tallyline_reporting::api::model::{Report, ReportId, ReportKey};
use tallyline_reporting::api::{ReportRepository, RepositoryError};
use tallyline_shared_kernel::api::model::Timestamp;

#[derive(Default)]
pub struct Repository(pub Vec<Report>);
impl ReportRepository for Repository {
    fn create_manual(
        &mut self,
        key: ReportKey,
        at: Timestamp,
        version: Option<&str>,
    ) -> Result<Report, RepositoryError> {
        let id = self.0.iter().map(|report| report.id().0).max().unwrap_or(0) + 1;
        let report =
            Report::manual(ReportId(id), key, at, version).map_err(|_| RepositoryError::Invalid)?;
        self.0.insert(0, report.clone());
        Ok(report)
    }
    fn load_draft(&mut self, id: ReportId) -> Result<Option<Report>, RepositoryError> {
        Ok(self.0.iter().find(|report| report.id() == id).cloned())
    }
    fn drafts(&mut self) -> Result<Vec<Report>, RepositoryError> {
        Ok(self.0.clone())
    }
    fn save_draft(&mut self, report: &Report, expected: u64) -> Result<(), RepositoryError> {
        let (index, stored) = self
            .0
            .iter()
            .enumerate()
            .find(|(_, stored)| stored.id() == report.id())
            .ok_or(RepositoryError::Invalid)?;
        if report.version() <= expected {
            return Err(RepositoryError::Invalid);
        }
        if stored.version() != expected {
            return Err(RepositoryError::Conflict);
        }
        self.0.remove(index);
        self.0.insert(0, report.clone());
        Ok(())
    }
}
