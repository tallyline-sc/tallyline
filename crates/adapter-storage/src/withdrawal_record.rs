// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact independently versioned withdrawal rows on the existing SQLite connection.

use rusqlite::{Connection, OptionalExtension};
use tallyline_reporting::api::model::{Report, ReportReleaseBinding};
use tallyline_submission::api::model::{
    JobId, SubmissionLifecycle, SubmissionRepositoryError, SubmissionServiceFence,
    SubmissionWithdrawal, WithdrawalClearance, WithdrawalOutcome,
};
fn invalid<T>(_: T) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Invalid
}
fn unavailable(_: rusqlite::Error) -> SubmissionRepositoryError {
    SubmissionRepositoryError::Unavailable
}
fn integer(value: u64) -> Result<i64, SubmissionRepositoryError> {
    value.try_into().map_err(invalid)
}
pub(crate) fn exists(
    connection: &Connection,
    job: JobId,
) -> Result<bool, SubmissionRepositoryError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM submission_withdrawals WHERE job_id=?1)",
            [integer(job.0)?],
            |row| row.get(0),
        )
        .map_err(unavailable)
}
pub(crate) fn jobs(connection: &Connection) -> Result<Vec<JobId>, SubmissionRepositoryError> {
    job_ids(
        connection,
        "SELECT job_id FROM submission_withdrawals ORDER BY job_id",
    )
}

pub(crate) fn append_service_fences(
    connection: &Connection,
    fences: &mut Vec<SubmissionServiceFence>,
) -> Result<(), SubmissionRepositoryError> {
    let held = job_ids(
        connection,
        "SELECT job_id FROM submission_withdrawals WHERE service_hold=1 ORDER BY job_id",
    )?;
    for job in held {
        let (source, released) = crate::lifecycle_source::load_with_release(connection, job)?;
        let ledger =
            load(connection, &source, &released)?.ok_or(SubmissionRepositoryError::Invalid)?;
        fences.extend(ledger.service_fences());
    }
    Ok(())
}

fn job_ids(connection: &Connection, query: &str) -> Result<Vec<JobId>, SubmissionRepositoryError> {
    let mut statement = connection.prepare(query).map_err(unavailable)?;
    statement
        .query_map([], |row| row.get::<_, i64>(0))
        .map_err(unavailable)?
        .map(|row| {
            Ok(JobId(
                row.map_err(unavailable)?.try_into().map_err(invalid)?,
            ))
        })
        .collect()
}
pub(crate) fn verify_report(
    connection: &Connection,
    report: &Report,
) -> Result<(), SubmissionRepositoryError> {
    if let Some(job) = report.release_binding().and_then(ReportReleaseBinding::job)
        && exists(connection, job)?
    {
        let (source, released) = crate::lifecycle_source::load_with_release(connection, job)?;
        return checked_ledger(connection, &source, &released, report).map(|_| ());
    }
    if !report.withdrawn_rows().is_empty() {
        return Err(SubmissionRepositoryError::Invalid);
    }
    Ok(())
}

pub(crate) fn load(
    connection: &Connection,
    source: &SubmissionLifecycle,
    released: &Report,
) -> Result<Option<SubmissionWithdrawal>, SubmissionRepositoryError> {
    load_with_report(connection, source, released).map(|(_, ledger)| ledger)
}

pub(crate) fn load_with_report(
    connection: &Connection,
    source: &SubmissionLifecycle,
    released: &Report,
) -> Result<(Report, Option<SubmissionWithdrawal>), SubmissionRepositoryError> {
    let report =
        crate::queue::report_document(connection, source.source().request().header().report)?
            .ok_or(SubmissionRepositoryError::Invalid)?;
    let ledger = checked_ledger(connection, source, released, &report)?;
    Ok((report, ledger))
}

fn checked_ledger(
    connection: &Connection,
    source: &SubmissionLifecycle,
    released: &Report,
    report: &Report,
) -> Result<Option<SubmissionWithdrawal>, SubmissionRepositoryError> {
    if !crate::queue::same_release(report, released)
        || tallyline_workflows::api::apply_submission_delivery(report, source.source())
            .map_err(invalid)?
            .is_none_or(|expected| expected.state() != report)
    {
        return Err(SubmissionRepositoryError::Invalid);
    }
    let record: Option<(i64, String, bool)> = connection
        .query_row(
            "SELECT revision,payload,service_hold FROM submission_withdrawals WHERE job_id=?1",
            [integer(source.job().0)?],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let ledger = record
        .map(|(revision, payload, held)| {
            let ledger = crate::withdrawal_document::decode(
                source,
                revision.try_into().map_err(invalid)?,
                &payload,
            )?;
            if ledger.service_fences().next().is_some() != held {
                return Err(SubmissionRepositoryError::Invalid);
            }
            Ok(ledger)
        })
        .transpose()?;
    let confirmed = ledger
        .iter()
        .flat_map(SubmissionWithdrawal::operations)
        .filter(|operation| matches!(operation.outcome(), Some(WithdrawalOutcome::Succeeded(_))))
        .map(|operation| operation.claim().row());
    if !confirmed
        .clone()
        .all(|row| report.withdrawn_rows().contains(&row))
        || confirmed.count() != report.withdrawn_rows().len()
    {
        return Err(SubmissionRepositoryError::Invalid);
    }
    Ok(ledger)
}
pub(crate) fn save(
    connection: &Connection,
    source: &SubmissionLifecycle,
    ledger: &SubmissionWithdrawal,
    expected: Option<u64>,
) -> Result<(), SubmissionRepositoryError> {
    let encoded = crate::withdrawal_document::encode(source, ledger)?;
    let held = ledger.service_fences().next().is_some();
    let job = integer(source.job().0)?;
    let revision = integer(ledger.revision())?;
    let changed = if let Some(previous) = expected {
        connection.execute(
            "UPDATE submission_withdrawals SET revision=?1,payload=?2,service_hold=?3
             WHERE job_id=?4 AND revision=?5",
            (revision, encoded, held, job, integer(previous)?),
        )
    } else {
        connection.execute(
            "INSERT INTO submission_withdrawals(job_id,revision,payload,service_hold)
             VALUES(?1,?2,?3,?4)",
            (job, revision, encoded, held),
        )
    }
    .map_err(unavailable)?;
    if changed != 1 {
        return Err(SubmissionRepositoryError::Conflict);
    }
    Ok(())
}
pub(crate) fn clearances(
    connection: &Connection,
) -> Result<Vec<WithdrawalClearance>, SubmissionRepositoryError> {
    let mut values = Vec::new();
    for job in jobs(connection)? {
        let (source, released) = crate::lifecycle_source::load_with_release(connection, job)?;
        values.extend(
            load(connection, &source, &released)?
                .ok_or(SubmissionRepositoryError::Invalid)?
                .clearances(),
        );
    }
    Ok(values)
}
