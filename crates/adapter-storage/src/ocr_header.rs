// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded report header and ordered commitments to the local page records.

use crate::api::StorageError;
use crate::ocr_choices::{self, Row};
use crate::ocr_findings::{self, Findings};
use crate::reports;
use crate::submission_request_document::{EnvironmentDocument, SideDocument};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::Duration;
use tallyline_capture::api::model::FrozenAssignment;
use tallyline_game::api::model::CaptureInstant;
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{
    GroupingWindow, ImageHash, ReportGroup, ReportKey, ScanForGrouping,
};
use tallyline_shared_kernel::api::model::{
    CaptureId, CommodityId, TerminalId, Timestamp, UexEnvironment,
};
use tallyline_workflows::api::model::{
    DraftEvidence, OcrChoices, OcrDraft, OcrPage, OcrPart, OcrReview,
};

#[path = "ocr_review.rs"]
mod review;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    group: Group,
    created_ms: u64,
    rows: Vec<Row>,
    findings: Findings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    review: Option<review::Review>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    terminal: u32,
    channel: String,
    side: SideDocument,
    environment: EnvironmentDocument,
    window_ms: u64,
    pages: Vec<PageBinding>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PageBinding {
    pub(crate) capture: [u8; 32],
    captured_ms: u64,
    pub(crate) digest: [u8; 32],
}

impl PageBinding {
    pub(crate) fn matches(&self, page: &OcrPage) -> bool {
        let origin = page.image.origin();
        self.capture == *origin.id.as_sha256()
            && origin.time.instant()
                == CaptureInstant::Certain(Timestamp::from_millis(self.captured_ms))
    }

    pub(crate) fn new(
        page: &tallyline_workflows::api::model::DraftPage,
        digest: ImageHash,
        payload: &str,
    ) -> Result<Self, StorageError> {
        let source = page.source();
        Ok(Self {
            capture: *source.capture().as_sha256(),
            captured_ms: source
                .time()
                .timestamp()
                .millis()
                .try_into()
                .map_err(|_| StorageError::InvalidCache)?,
            digest: commitment(source.capture(), digest, payload),
        })
    }
}

pub(crate) fn binding(report: i64, payload: &str) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"tallyline.ocr-report.v1")
        .chain_update(report.to_be_bytes())
        .chain_update(payload.as_bytes())
        .finalize()
        .into()
}

pub(crate) fn commitment(capture: CaptureId, digest: ImageHash, payload: &str) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"tallyline.ocr-page.v1")
        .chain_update(capture.as_sha256())
        .chain_update(digest.bytes())
        .chain_update(payload.as_bytes())
        .finalize()
        .into()
}

pub(crate) fn prepare(
    draft: &DraftEvidence,
    pages: Vec<PageBinding>,
) -> Result<Header, StorageError> {
    let source = draft
        .pages()
        .first()
        .ok_or(StorageError::InvalidCache)?
        .source();
    let group = Group {
        terminal: draft.key().terminal().0,
        channel: reports::environment_name(draft.key().environment()).to_owned(),
        side: draft.key().side().into(),
        environment: source.environment().into(),
        window_ms: draft
            .window()
            .duration()
            .as_millis()
            .try_into()
            .map_err(|_| StorageError::InvalidCache)?,
        pages,
    };
    Ok(Header {
        group,
        created_ms: 0,
        review: None,
        rows: ocr_choices::encode(draft),
        findings: ocr_findings::encode(draft.review().findings()),
    })
}

pub(crate) struct Membership {
    pub(crate) group: ReportGroup,
    pub(crate) environment: UexEnvironment,
    key: ReportKey,
}

impl Group {
    fn membership(self) -> Result<Membership, StorageError> {
        let key = ReportKey::new(
            TerminalId(self.terminal),
            self.side.into(),
            reports::parse_environment(&self.channel).map_err(|_| StorageError::InvalidCache)?,
        )
        .map_err(|_| StorageError::InvalidCache)?;
        let window = GroupingWindow::new(Duration::from_millis(self.window_ms))
            .map_err(|_| StorageError::InvalidCache)?;
        let mut scans = Vec::with_capacity(self.pages.len());
        for page in self.pages {
            scans.push(
                ScanForGrouping::new(
                    CaptureId::from_sha256(page.capture),
                    Some(key.terminal()),
                    Some(key.side()),
                    key.environment(),
                    CaptureInstant::Certain(Timestamp::from_millis(page.captured_ms)),
                )
                .map_err(|_| StorageError::InvalidCache)?,
            );
        }
        let [group] = ReportGrouper::new(window)
            .group(scans)
            .map_err(|_| StorageError::InvalidCache)?
            .try_into()
            .map_err(|_| StorageError::InvalidCache)?;
        Ok(Membership {
            group,
            environment: self.environment.into(),
            key,
        })
    }
}

impl Header {
    pub(crate) fn revision(&self) -> u64 {
        self.review
            .as_ref()
            .map_or(0, |review| review.revision.get())
    }

    pub(crate) fn merge(mut self, other: Self, part: OcrPart) -> Result<Self, StorageError> {
        self.group.pages.extend(other.group.pages);
        let mut times: Vec<_> = self
            .group
            .pages
            .iter()
            .map(|page| page.captured_ms)
            .collect();
        times.sort_unstable();
        for (start, end) in times.iter().zip(times.iter().skip(1)) {
            self.group.window_ms = self.group.window_ms.max(end - start);
        }
        let [result] = self.reassemble([part])?;
        Ok(result)
    }

    pub(crate) fn split(self, parts: [OcrPart; 2]) -> Result<[Header; 2], StorageError> {
        self.reassemble(parts)
    }

    fn reassemble<const N: usize>(self, parts: [OcrPart; N]) -> Result<[Self; N], StorageError> {
        let mut pages: BTreeMap<_, _> = self
            .group
            .pages
            .into_iter()
            .map(|page| (page.capture, page))
            .collect();
        let mut result = Vec::with_capacity(N);
        let mut channel = self.group.channel;
        for (index, part) in parts.into_iter().enumerate() {
            let group = Group {
                terminal: self.group.terminal,
                channel: if index + 1 == N {
                    std::mem::take(&mut channel)
                } else {
                    channel.clone()
                },
                side: self.group.side,
                environment: self.group.environment,
                window_ms: self.group.window_ms,
                pages: part
                    .pages
                    .iter()
                    .map(|id| {
                        pages
                            .remove(id.as_sha256())
                            .ok_or(StorageError::InvalidCache)
                    })
                    .collect::<Result<_, _>>()?,
            };
            result.push(Self {
                group,
                created_ms: self.created_ms,
                rows: ocr_choices::partition(&part.choices),
                findings: ocr_findings::encode(&part.findings),
                review: Some(review::Review::encode(part.review)?),
            });
        }
        if !pages.is_empty() {
            return Err(StorageError::InvalidCache);
        }
        result.try_into().map_err(|_| StorageError::InvalidCache)
    }

    pub(crate) fn reviewed(
        mut self,
        choices: &BTreeMap<CommodityId, OcrChoices>,
        decisions: OcrReview,
    ) -> Result<String, StorageError> {
        ocr_choices::update(&mut self.rows, choices)?;
        self.review = Some(review::Review::encode(decisions)?);
        self.encode()
    }

    pub(crate) fn encode(&self) -> Result<String, StorageError> {
        serde_json::to_string(self).map_err(|_| StorageError::InvalidCache)
    }

    pub(crate) fn at(&mut self, now: Timestamp) -> Result<String, StorageError> {
        self.created_ms = now
            .millis()
            .try_into()
            .map_err(|_| StorageError::InvalidCache)?;
        self.encode()
    }

    pub(crate) fn pages(&self) -> &[PageBinding] {
        &self.group.pages
    }

    pub(crate) fn membership(self) -> Result<Membership, StorageError> {
        self.group.membership()
    }

    pub(crate) fn open<I>(
        self,
        id: I,
        binding: [u8; 32],
        pages: Vec<OcrPage>,
    ) -> Result<OcrDraft<I>, StorageError> {
        let ids = pages
            .iter()
            .map(|page| page.image.origin().id)
            .collect::<Vec<_>>();
        let choices = ocr_choices::decode(self.rows, &pages)?;
        let findings = ocr_findings::decode(self.findings, &ids)?;
        let created_at = Timestamp::from_millis(self.created_ms);
        let membership = self.group.membership()?;
        let key = membership.key;
        for page in &pages {
            if !matches!(page.image.assignment(), FrozenAssignment::Bound {
                channel, environment, ..
            } if channel == key.environment() && environment == membership.environment)
                || page
                    .cards
                    .iter()
                    .any(|card| card.row.side != Some(key.side()))
            {
                return Err(StorageError::InvalidCache);
            }
        }
        let CaptureInstant::Certain(observed) = membership.group.observed_at() else {
            return Err(StorageError::InvalidCache);
        };
        let review = match self.review {
            Some(review) => {
                review.decode(observed, binding, key, membership.environment, &choices)?
            }
            None if choices
                .values()
                .any(|row| row.sizes.is_some() || row.status.is_some()) =>
            {
                return Err(StorageError::InvalidCache);
            }
            None => OcrReview {
                binding,
                ..OcrReview::default()
            },
        };
        Ok(OcrDraft {
            id,
            review,
            key,
            observed_at: membership.group.observed_at(),
            created_at,
            choices,
            findings,
            pages,
        })
    }
}
