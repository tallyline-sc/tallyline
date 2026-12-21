// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only page and size review for a Draft and its supplied capture group.

use crate::group_review::GroupReview;
use crate::observed_commodity;
use std::collections::HashMap;

use tallyline_game::api::model::GameCommodityNames;
use tallyline_recognition::api::model::{
    CardGeometry, LayoutRefusal, ListViewport, LocationEvidence, NameDecision, NameEvidence,
    NumericProfile, PreparedPanels, Scan, ScanError, ScrollError, ScrollPage, SendThreshold,
    ShopReading, StitchError,
};
use tallyline_recognition::api::{self, CommodityResolver, ShopDetector, StitchingService};
use tallyline_reference_data::api::model::{NameSettings, ReferenceSnapshot};
use tallyline_reporting::api::model::{CargoRefusal, CargoRowReview, Report, ReportMembership};
use tallyline_reporting::api::{ManualReviewer, RepositoryError};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};

/// A supplied shop page with its observed names in original candidate order.
pub struct CargoPage<'text> {
    page: ScrollPage,
    shop: ShopReading,
    selector: LocationEvidence<'text>,
    names: Vec<NameEvidence<'text>>,
}

impl<'text> CargoPage<'text> {
    /// Assesses outlines and reads isolated numbers and sizes in the same shop pass.
    ///
    /// # Errors
    /// Refuses invalid or overlapping cards and failed shop observations.
    pub fn read(
        page: ScrollPage,
        panels: &PreparedPanels<impl Copy>,
        viewport: ListViewport,
        profile: NumericProfile,
        cards: Vec<(CardGeometry<'_>, NameEvidence<'text>)>,
        selector: LocationEvidence<'text>,
        detector: &mut dyn ShopDetector,
    ) -> Result<Self, LayoutRefusal> {
        let (geometry, names): (Vec<_>, _) = cards.into_iter().unzip();
        let layout = api::assess_layout(panels, viewport, &geometry)?;
        let shop = layout.read_shop_fields(panels, detector, profile)?;
        Ok(Self {
            page,
            shop,
            names,
            selector,
        })
    }

    fn resolve(&self, resolver: &CommodityResolver<'_>) -> Vec<NameDecision> {
        self.names
            .iter()
            .map(|&name| resolver.resolve(name))
            .collect()
    }
}

/// The report and the exact comparison policy for an in-memory assessment.
#[derive(Clone, PartialEq)]
pub struct CargoContext<'a> {
    /// Current editable report, including unpersisted changes.
    pub draft: &'a Report,
    /// Retained scan group for the selected report.
    pub membership: ReportMembership<'a>,
    /// Current channel mapping and comparison rules.
    pub reviewer: ManualReviewer,
    /// Reference data for the mapped environment.
    pub snapshot: &'a ReferenceSnapshot,
    /// Assessment time for reference ages.
    pub now: Timestamp,
    /// Global spelling comparison policy.
    pub names: NameSettings,
    /// Localised spellings of the mapped catalogue.
    pub localised: Option<&'a GameCommodityNames>,
    /// Effective threshold for unconfirmed readings.
    pub threshold: SendThreshold,
}

/// The stage that refused a size assessment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoReviewError {
    /// The reference data belongs to a different context.
    Reference(RepositoryError),
    /// A page has invalid name evidence.
    Page(ScanError),
    /// The set of page identities is empty or ambiguous.
    Pages(ScrollError),
    /// Report membership or a commodity association is invalid.
    Association(CargoRefusal),
}

/// Whole-group evidence and sizes for uniquely identified Draft rows.
pub struct CargoProposals<'a> {
    context: &'a CargoContext<'a>,
    group: GroupReview,
    rows: HashMap<RowId, CargoRowReview<'a>>,
}

impl CargoProposals<'_> {
    /// Returns the group evidence while the Draft and its comparison inputs still match.
    #[must_use]
    pub fn group(&self, current: &CargoContext<'_>) -> Option<&GroupReview> {
        (current == self.context).then_some(&self.group)
    }

    /// Returns an assessment only while the same Draft and comparison inputs apply.
    #[must_use]
    pub fn row(&self, current: &CargoContext<'_>, id: RowId) -> Option<&CargoRowReview<'_>> {
        if current != self.context {
            return None;
        }
        self.rows.get(&id)
    }
}

/// Checks the group and its size readings without editing or approving the report.
/// Repeated cards withhold that commodity's sizes and appear in the group evidence.
///
/// # Errors
/// Refuses invalid scans, mismatched references, inconsistent membership and invalid field sources.
pub fn review_cargo<'a>(
    context: &'a CargoContext<'a>,
    pages: &[CargoPage<'_>],
) -> Result<CargoProposals<'a>, CargoReviewError> {
    let draft = context.draft;
    let assessor = context
        .reviewer
        .deviations(draft.key(), context.snapshot, context.now)
        .map_err(CargoReviewError::Reference)?;
    let resolver = CommodityResolver::new(context.snapshot, context.names);
    let resolver = match context.localised {
        Some(labels) => resolver.with_game_names(labels),
        None => resolver,
    };
    let decisions: Vec<_> = pages.iter().map(|page| page.resolve(&resolver)).collect();
    let scans = pages
        .iter()
        .zip(&decisions)
        .map(|(page, names)| Scan::new(page.page, &page.shop, names))
        .collect::<Result<Vec<_>, _>>()
        .map_err(CargoReviewError::Page)?;
    let stitched = StitchingService::new(draft.key().side())
        .stitch(&scans)
        .map_err(CargoReviewError::Pages)?;
    let review = assessor
        .cargo_review(draft, context.membership, &stitched)
        .map_err(CargoReviewError::Association)?;
    let by_capture: HashMap<_, _> = pages
        .iter()
        .map(|page| (page.page.capture(), page))
        .collect();
    let mut rows = HashMap::new();
    for row in draft.rows() {
        let assessment = review.row(row.id(), context.threshold, |source| {
            let page = by_capture.get(&source.capture())?;
            page.shop
                .cargo(source.card_index(), draft.key().side(), page.selector)
        });
        match assessment {
            Ok(value) => {
                rows.insert(row.id(), value);
            }
            Err(
                CargoRefusal::NoMatchingRow
                | CargoRefusal::InvalidSources(StitchError::DuplicateCapture),
            ) => {}
            Err(reason) => return Err(CargoReviewError::Association(reason)),
        }
    }
    let observations = observed_commodity::collect(&stitched, |capture| {
        by_capture.get(&capture).map(|page| page.shop.numbers())
    })
    .ok_or(CargoReviewError::Association(CargoRefusal::WrongGroup))?;
    let group = GroupReview::assess(
        draft.key().terminal(),
        &stitched,
        context.snapshot,
        context.now,
        context.names,
        observations,
    );
    Ok(CargoProposals {
        context,
        group,
        rows,
    })
}
