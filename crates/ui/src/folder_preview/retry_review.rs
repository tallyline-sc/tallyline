// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local review of files set aside before capture creation.

use super::FolderTicket;
use crate::api::ShellState;
use crate::api::model::ImportIssue;
use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::time::SystemTime;
use tallyline_capture::api::model::CaptureFolders;
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

/// A single entry from the register at the time of review.
#[derive(Clone, PartialEq, Eq)]
pub struct RetryFile {
    /// Digest of the original bytes.
    pub id: CaptureId,
    /// Original absolute path for local disclosure only.
    pub path: PathBuf,
    /// Original length in bytes.
    pub size: u64,
    /// Last change observed on the original handle.
    pub modified: SystemTime,
    /// Registration time.
    pub observed: Timestamp,
    /// Reason for setting the file aside.
    pub issue: ImportIssue,
}

impl Debug for RetryFile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RetryFile")
            .field("issue", &self.issue)
            .finish_non_exhaustive()
    }
}

/// One explicit request to read local metadata without opening images.
pub struct RetryLookup {
    /// Session folders in display order.
    pub folders: CaptureFolders,
    /// Exclusive position in digest order.
    pub after: Option<CaptureId>,
    /// Identifies this request until the user leaves the queue.
    pub ticket: FolderTicket,
}

/// Result of one bounded register lookup.
#[derive(Debug)]
pub enum RetryResult {
    /// One unclaimed refusal and matching enabled folders.
    Found {
        /// Metadata to recheck before opening the original.
        file: RetryFile,
        /// Zero-based indices in the requested session list.
        folders: Vec<usize>,
    },
    /// No more refusals in this direction.
    End,
    /// The local metadata could not be verified.
    Unavailable,
}

#[derive(Default)]
pub(crate) enum RetryReview {
    #[default]
    Closed,
    Loading {
        ticket: FolderTicket,
        outgoing: Option<RetryLookup>,
    },
    Showing {
        result: RetryResult,
        revealed: bool,
    },
}

impl ShellState {
    /// Takes the current register lookup once.
    pub fn take_retry_lookup(&mut self) -> Option<RetryLookup> {
        match &mut self.folder_list.review {
            RetryReview::Loading { outgoing, .. } => outgoing.take(),
            RetryReview::Closed | RetryReview::Showing { .. } => None,
        }
    }
}

impl RetryReview {
    pub(crate) fn receive(&mut self, ticket: &FolderTicket, result: RetryResult) {
        if let Self::Loading {
            ticket: current,
            outgoing: None,
        } = self
            && current.same_scan(ticket)
            && !ticket.cancelled()
        {
            *self = Self::Showing {
                result,
                revealed: false,
            };
        }
    }

    pub(crate) fn close(&mut self) {
        if let Self::Loading { ticket, .. } = self {
            ticket.cancel();
        }
        *self = Self::Closed;
    }

    pub(super) fn conceal(&mut self) {
        if let Self::Showing { revealed, .. } = self {
            *revealed = false;
        }
    }

    pub(super) fn request(&mut self, folders: &CaptureFolders, after: Option<CaptureId>) {
        let ticket = FolderTicket::default();
        *self = Self::Loading {
            outgoing: Some(RetryLookup {
                folders: folders.clone(),
                after,
                ticket: ticket.clone(),
            }),
            ticket,
        };
    }
}
