// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versioned decisions inside the bounded report commitment.

use crate::api::StorageError;
use crate::ocr_page::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Display;
use tallyline_reporting::api::model::ReportKey;
use tallyline_shared_kernel::api::model::{
    AgeConfirmation, AgeValidity, ObservationAgeSettings, Timestamp,
};
use tallyline_shared_kernel::api::model::{CommodityId, UexEnvironment};
use tallyline_workflows::api::model::{
    OcrApproval, OcrChoices, OcrEarlier, OcrField, OcrReview, OcrVersionApproval,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    pub(super) revision: std::num::NonZeroU64,
    earlier: Option<Earlier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<Publication>,
    age: Option<Age>,
    major_prices: Vec<MajorAmount>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    major_stocks: Vec<MajorAmount>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    major_statuses: Vec<MajorAmount>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    label: String,
    since_ms: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Earlier {
    time_ms: u64,
    version: Version,
    #[serde(default)]
    recorded_expired: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Age {
    observed_ms: u64,
    confirmed_ms: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MajorAmount {
    commodity: u32,
    amount: String,
}

fn encode_amounts<T: Display>(values: BTreeMap<CommodityId, OcrApproval<T>>) -> Vec<MajorAmount> {
    values
        .into_iter()
        .map(|(id, approval)| MajorAmount {
            commodity: id.0,
            amount: approval.field.value.to_string(),
        })
        .collect()
}

fn decode_amounts<T: Display>(
    amounts: Vec<MajorAmount>,
    key: ReportKey,
    environment: UexEnvironment,
    choice: impl Fn(CommodityId) -> Option<OcrField<T>>,
) -> Result<BTreeMap<CommodityId, OcrApproval<T>>, StorageError> {
    let mut approvals = BTreeMap::new();
    for amount in amounts {
        let id = CommodityId(amount.commodity);
        let field = choice(id).ok_or(StorageError::InvalidCache)?;
        if field.value.to_string() != amount.amount
            || approvals
                .insert(
                    id,
                    OcrApproval {
                        key,
                        environment,
                        field,
                    },
                )
                .is_some()
        {
            return Err(StorageError::InvalidCache);
        }
    }
    Ok(approvals)
}

fn millis(time: Timestamp) -> Result<u64, StorageError> {
    time.millis()
        .try_into()
        .map_err(|_| StorageError::InvalidCache)
}

impl Review {
    pub(super) fn encode(review: OcrReview) -> Result<Self, StorageError> {
        let earlier = match review.earlier {
            Some(earlier) => Some(Earlier {
                time_ms: millis(earlier.time)?,
                version: earlier.version.into(),
                recorded_expired: earlier.recorded_expired,
            }),
            None => None,
        };
        let version = match review.version {
            Some(choice) => Some(Publication {
                since_ms: millis(choice.since())?,
                label: choice.label().to_owned(),
            }),
            None => None,
        };
        let age = match review.age {
            Some(age) => Some(Age {
                observed_ms: millis(age.observed_at())?,
                confirmed_ms: millis(age.confirmed_at())?,
            }),
            None => None,
        };
        Ok(Self {
            revision: review
                .revision
                .try_into()
                .map_err(|_| StorageError::InvalidCache)?,
            earlier,
            version,
            age,
            major_prices: encode_amounts(review.major_prices),
            major_stocks: encode_amounts(review.major_stocks),
            major_statuses: encode_amounts(review.major_statuses),
        })
    }

    pub(super) fn decode(
        self,
        observed: Timestamp,
        binding: [u8; 32],
        key: ReportKey,
        environment: UexEnvironment,
        choices: &BTreeMap<CommodityId, OcrChoices>,
    ) -> Result<OcrReview, StorageError> {
        let earlier = match self.earlier {
            Some(value) => {
                let time = Timestamp::from_millis(value.time_ms);
                if time >= observed || value.recorded_expired && self.age.is_some() {
                    return Err(StorageError::InvalidCache);
                }
                Some(OcrEarlier {
                    time,
                    version: value.version.decode()?,
                    recorded_expired: value.recorded_expired,
                })
            }
            None => None,
        };
        let version = match self.version {
            Some(value) => {
                if earlier.as_ref().is_some_and(|entry| entry.recorded_expired) {
                    return Err(StorageError::InvalidCache);
                }
                Some(
                    OcrVersionApproval::restore(
                        value.label,
                        Timestamp::from_millis(value.since_ms),
                    )
                    .map_err(|_| StorageError::InvalidCache)?,
                )
            }
            None => None,
        };
        let time = earlier.as_ref().map_or(observed, |value| value.time);
        let age = self.age.map(|age| age.decode(time)).transpose()?;
        let major_prices = decode_amounts(self.major_prices, key, environment, |id| {
            choices.get(&id)?.price
        })?;
        let major_stocks = decode_amounts(self.major_stocks, key, environment, |id| {
            choices.get(&id)?.stock
        })?;
        let major_statuses = decode_amounts(self.major_statuses, key, environment, |id| {
            choices.get(&id)?.status_field()
        })?;
        let count = major_prices.len()
            + major_statuses.len()
            + major_stocks.len()
            + usize::from(earlier.is_some())
            + usize::from(version.is_some())
            + usize::from(age.is_some());
        if u64::try_from(count).map_err(|_| StorageError::InvalidCache)? > self.revision.get() {
            return Err(StorageError::InvalidCache);
        }
        Ok(OcrReview {
            revision: self.revision.get(),
            binding,
            major_prices,
            major_stocks,
            major_statuses,
            earlier,
            version,
            age,
        })
    }
}

impl Age {
    fn decode(self, observed: Timestamp) -> Result<AgeConfirmation, StorageError> {
        let confirmed = Timestamp::from_millis(self.confirmed_ms);
        let age = AgeConfirmation::new(Timestamp::from_millis(self.observed_ms), confirmed)
            .map_err(|_| StorageError::InvalidCache)?;
        if age.observed_at() != observed
            || confirmed == observed
            || ObservationAgeSettings::baseline().assess(observed, None, confirmed)
                == AgeValidity::TooOld
        {
            return Err(StorageError::InvalidCache);
        }
        Ok(age)
    }
}
