// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stored time attribution and immutable environment decision of a folder import.

use crate::api::StorageError;
use crate::reports;
use crate::submission_request_document::EnvironmentDocument;
use serde::{Deserialize, Serialize};
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSource, EnvironmentSource, FrozenAssignment,
    ImportedCapture, PendingReason,
};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    captured_ms: u64,
    source: TimeSource,
    uncertain: bool,
    assignment: Assignment,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TimeSource {
    FileName,
    FileMtime,
    User,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Selection {
    Path,
    Fixed,
    User,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Assignment {
    Bound {
        channel: String,
        environment: EnvironmentDocument,
        source: Selection,
    },
    Conflict {
        folder: String,
        observed: String,
    },
    UnknownFolder,
    AskEveryImage,
}

impl From<FrozenAssignment> for Assignment {
    fn from(value: FrozenAssignment) -> Self {
        match value {
            FrozenAssignment::Bound {
                channel,
                environment,
                source,
            } => Self::Bound {
                channel: reports::environment_name(channel).to_owned(),
                environment: environment.into(),
                source: match source {
                    EnvironmentSource::Path => Selection::Path,
                    EnvironmentSource::Fixed => Selection::Fixed,
                    EnvironmentSource::User => Selection::User,
                },
            },
            FrozenAssignment::Pending(PendingReason::Conflict { folder, observed }) => {
                Self::Conflict {
                    folder: reports::environment_name(folder).to_owned(),
                    observed: reports::environment_name(observed).to_owned(),
                }
            }
            FrozenAssignment::Pending(PendingReason::UnknownFolder) => Self::UnknownFolder,
            FrozenAssignment::Pending(PendingReason::AskEveryImage) => Self::AskEveryImage,
        }
    }
}

fn game_channel(name: &str) -> Result<GameEnvironment, StorageError> {
    reports::parse_environment(name).map_err(|_| StorageError::InvalidCache)
}

impl TryFrom<Assignment> for FrozenAssignment {
    type Error = StorageError;

    fn try_from(value: Assignment) -> Result<Self, Self::Error> {
        Ok(match value {
            Assignment::Bound {
                channel,
                environment,
                source,
            } => Self::Bound {
                channel: game_channel(&channel)?,
                environment: environment.into(),
                source: match source {
                    Selection::Path => EnvironmentSource::Path,
                    Selection::Fixed => EnvironmentSource::Fixed,
                    Selection::User => EnvironmentSource::User,
                },
            },
            Assignment::Conflict { folder, observed } => Self::Pending(PendingReason::Conflict {
                folder: game_channel(&folder)?,
                observed: game_channel(&observed)?,
            }),
            Assignment::UnknownFolder => Self::Pending(PendingReason::UnknownFolder),
            Assignment::AskEveryImage => Self::Pending(PendingReason::AskEveryImage),
        })
    }
}

pub(super) fn encode(image: ImportedCapture) -> Result<String, StorageError> {
    serde_json::to_string(&document(image)?).map_err(|_| StorageError::InvalidCache)
}

pub(crate) fn document(image: ImportedCapture) -> Result<Document, StorageError> {
    let time = image.origin().time;
    Ok(Document {
        captured_ms: u64::try_from(time.timestamp().millis())
            .map_err(|_| StorageError::InvalidCache)?,
        source: match time.source() {
            CaptureTimeSource::FileName => TimeSource::FileName,
            CaptureTimeSource::FileMtime => TimeSource::FileMtime,
            CaptureTimeSource::User => TimeSource::User,
            CaptureTimeSource::PasteTime | CaptureTimeSource::ClipboardEvent => {
                return Err(StorageError::InvalidCache);
            }
        },
        uncertain: matches!(time.instant(), CaptureInstant::Uncertain(_)),
        assignment: image.assignment().into(),
    })
}

pub(super) fn decode(id: CaptureId, payload: &str) -> Result<ImportedCapture, StorageError> {
    let document: Document =
        serde_json::from_str(payload).map_err(|_| StorageError::InvalidCache)?;
    restore(id, document)
}

pub(crate) fn restore(id: CaptureId, document: Document) -> Result<ImportedCapture, StorageError> {
    let timestamp = Timestamp::from_millis(document.captured_ms);
    let instant = if document.uncertain {
        CaptureInstant::Uncertain(timestamp)
    } else {
        CaptureInstant::Certain(timestamp)
    };
    let source = match document.source {
        TimeSource::FileName => CaptureTimeSource::FileName,
        TimeSource::FileMtime => CaptureTimeSource::FileMtime,
        TimeSource::User => CaptureTimeSource::User,
    };
    let time = CaptureTime::reconstitute(source, instant).ok_or(StorageError::InvalidCache)?;
    ImportedCapture::reconstitute(CaptureOrigin { id, time }, document.assignment.try_into()?)
        .ok_or(StorageError::InvalidCache)
}
