// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit decisions for unobserved commodities at the selected terminal.

#[path = "missing_edits.rs"]
mod edits;

use crate::{shop, support};
use tallyline_game::api::model::{CaptureInstant, EnvironmentMapping, GameEnvironment};
use tallyline_recognition::api::model::{
    NameDecision, Scan, ScrollPage, ScrollThumb, ShopReading, StitchedScan,
    TerminalResolutionSettings,
};
use tallyline_recognition::api::{StitchingService, TerminalResolver};
use tallyline_reporting::api::model::{
    MissingDecisions, MissingRefusal, ReportId, ReportMembership, ReportState, ScanForGrouping,
};
use tallyline_reporting::api::{MissingReview, ReportGrouper};
use tallyline_shared_kernel::api::model::{
    CommodityId, TerminalId, Timestamp, TradeSide, UexEnvironment,
};

const GOLD: CommodityId = CommodityId(42);
const NOW: Timestamp = Timestamp::from_seconds(1_000);

fn source(seed: u8) -> Result<ScanForGrouping, String> {
    let key = support::key().map_err(|error| error.to_string())?;
    ScanForGrouping::new(
        crate::capture(seed),
        Some(key.terminal()),
        Some(key.side()),
        key.environment(),
        CaptureInstant::Certain(NOW),
    )
    .map_err(|error| format!("{error:?}"))
}

fn page(source: ScanForGrouping) -> ScrollPage {
    ScrollPage::new(
        source.capture(),
        source.instant(),
        ScrollThumb::new(0, 100, 100),
    )
}

fn stitch(shop: &ShopReading, source: ScanForGrouping) -> Result<StitchedScan<'_>, String> {
    StitchingService::new(TradeSide::Buy)
        .stitch(&[Scan::new(page(source), shop, &[]).map_err(|error| format!("{error:?}"))?])
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn r_val_5_q_decision__a_current_listing_only_offers_the_unseen_good_until_selected() {
    let scan = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![scan])
        .expect("one group");
    let draft = crate::existing(1, &groups[0]).expect("Draft");
    let shop = shop::expanded().expect("synthetic shop");
    let initial =
        assess(draft, &stitch(&shop, scan).expect("stitched page")).expect("full coverage");
    assert_eq!(initial.eligible(), &[GOLD]);
    assert!(initial.marked().next().is_none());
    let selected = initial.mark_missing(GOLD).expect("eligible Gold");
    assert_eq!(selected.marked().collect::<Vec<_>>(), [GOLD]);
    assert!(initial.marked().next().is_none());
}

fn assess(
    draft: ReportMembership<'_>,
    stitched: &StitchedScan<'_>,
) -> Result<MissingDecisions, MissingRefusal> {
    let reference =
        support::snapshot(UexEnvironment::Live).map_err(|_| MissingRefusal::Unavailable)?;
    let resolver = TerminalResolver::new(&reference, NOW, TerminalResolutionSettings::default());
    MissingReview::assess(draft, stitched, &EnvironmentMapping::default(), &resolver)
}

#[test]
fn r_val_5_q_decision__only_a_draft_with_a_resolved_report_key_can_offer_a_mark() {
    let scan = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![scan])
        .expect("one group");
    let sent = ReportMembership::new(ReportId(1), ReportState::Submitted, &groups[0])
        .expect("submitted membership");
    let shop = shop::expanded().expect("synthetic shop");
    let stitched = stitch(&shop, scan).expect("stitched page");
    assert_eq!(
        assess(sent, &stitched).unwrap_err(),
        MissingRefusal::NotDraft
    );
    for (terminal, side) in [(None, Some(TradeSide::Buy)), (Some(TerminalId(11)), None)] {
        let unresolved = ScanForGrouping::new(
            scan.capture(),
            terminal,
            side,
            GameEnvironment::Live,
            scan.instant(),
        )
        .expect("unresolved source");
        let groups = ReportGrouper::default()
            .group(vec![unresolved])
            .expect("one unresolved group");
        let draft = crate::existing(1, &groups[0]).expect("Draft");
        assert_eq!(
            assess(draft, &stitched).unwrap_err(),
            MissingRefusal::Unresolved
        );
    }
}

#[test]
fn r_val_5_q_decision__hidden_stock_or_a_scroll_gap_prevents_a_missing_claim() {
    let source = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("one group");
    let draft = crate::existing(1, &groups[0]).expect("Draft");
    for label in ["OUT OF STOCK +", "OUT OF STOCK", "unreadable"] {
        let shop = shop::with_heading(label).expect("synthetic shop");
        let stitched = stitch(&shop, source).expect("stitched page");
        assert_eq!(
            assess(draft, &stitched).unwrap_err(),
            MissingRefusal::Incomplete
        );
    }
    let shop = shop::expanded().expect("synthetic shop");
    for thumb in [
        None,
        ScrollThumb::new(0, 98, 100),
        ScrollThumb::new(20, 100, 100),
    ] {
        let page = ScrollPage::new(source.capture(), source.instant(), thumb);
        let stitched = StitchingService::new(TradeSide::Buy)
            .stitch(&[Scan::new(page, &shop, &[]).expect("empty shop")])
            .expect("single page");
        assert_eq!(
            assess(draft, &stitched).unwrap_err(),
            MissingRefusal::Incomplete
        );
    }
}

#[test]
fn r_val_5_q_decision__every_source_and_instant_must_match_the_selected_report_side() {
    let source = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("one group");
    let draft = crate::existing(1, &groups[0]).expect("Draft");
    let shop = shop::expanded().expect("synthetic shop");
    let track = page(source).thumb();
    for other in [
        ScrollPage::new(crate::capture(2), source.instant(), track),
        ScrollPage::new(crate::capture(1), CaptureInstant::Uncertain(NOW), track),
        ScrollPage::new(
            crate::capture(1),
            CaptureInstant::Certain(Timestamp::from_seconds(999)),
            track,
        ),
    ] {
        let stitched = StitchingService::new(TradeSide::Buy)
            .stitch(&[Scan::new(other, &shop, &[]).expect("empty shop")])
            .expect("single page");
        assert_eq!(
            assess(draft, &stitched).unwrap_err(),
            MissingRefusal::WrongGroup
        );
    }
    let sell = ScanForGrouping::new(
        crate::capture(1),
        Some(TerminalId(11)),
        Some(TradeSide::Sell),
        GameEnvironment::Live,
        source.instant(),
    )
    .expect("Sell key");
    let groups = ReportGrouper::default()
        .group(vec![sell])
        .expect("Sell group");
    let draft = crate::existing(1, &groups[0]).expect("Draft");
    assert_eq!(
        assess(draft, &stitch(&shop, source).expect("stitched page")).unwrap_err(),
        MissingRefusal::WrongGroup
    );
}

#[test]
fn r_val_5_q_decision__marks_are_reversible_and_cannot_be_repeated_or_moved() {
    let source = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("one group");
    let shop = shop::expanded().expect("synthetic shop");
    let stitched = stitch(&shop, source).expect("stitched page");
    let decisions =
        assess(crate::existing(1, &groups[0]).expect("Draft"), &stitched).expect("full coverage");
    let snapshot = support::snapshot(UexEnvironment::Live).expect("LIVE reference");
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let other = crate::existing(2, &groups[0]).expect("different Draft");
    assert_eq!(
        decisions
            .recheck(other, &stitched, &EnvironmentMapping::default(), &resolver)
            .unwrap_err(),
        MissingRefusal::WrongReport
    );
    assert!(decisions.mark_missing(CommodityId(43)).is_err());
    let marked = decisions.mark_missing(GOLD).expect("eligible Gold");
    assert!(marked.mark_missing(GOLD).is_err());
    assert!(marked.unmark_missing(CommodityId(43)).is_err());
    let cleared = marked.unmark_missing(GOLD).expect("existing mark");
    assert!(cleared.marked().next().is_none());
    assert!(cleared.unmark_missing(GOLD).is_err());
}

#[test]
fn r_val_5_q_decision__an_unreadable_clipped_name_cannot_support_a_missing_claim() {
    let source = source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let clipped = shop::clipped_name().expect("synthetic shop");
    let scan = Scan::new(page(source), &clipped, &[NameDecision::Unmatched]).expect("partial card");
    let stitched = StitchingService::new(TradeSide::Buy)
        .stitch(&[scan])
        .expect("single page");
    assert!(stitched.coverage().full_coverage());
    assert!(stitched.partial_only().next().is_none());
    assert_eq!(
        assess(draft, &stitched).unwrap_err(),
        MissingRefusal::PossibleObservation
    );
}

#[test]
fn r_val_5_q_decision__an_excluded_sell_card_still_accounts_for_its_name() {
    const ICE: CommodityId = CommodityId(43);
    let source = ScanForGrouping::new(
        crate::capture(1),
        Some(TerminalId(11)),
        Some(TradeSide::Sell),
        GameEnvironment::Live,
        source(1).expect("scan source").instant(),
    )
    .expect("valid scan");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let snapshot = support::listed(
        UexEnvironment::Live,
        TradeSide::Sell,
        &[(ICE, "Ice", "ICE"), (GOLD, "Gold", "GOLD")],
    )
    .expect("Sell catalogue");
    let mapping = EnvironmentMapping::default();
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let card = shop::sell().expect("synthetic shop");
    let names = [NameDecision::Unique(GOLD)];
    let observed = StitchingService::new(TradeSide::Sell)
        .stitch(&[Scan::new(page(source), &card, &names).expect("excluded card")])
        .expect("single page");
    assert!(observed.rows().is_empty());
    let choices =
        MissingReview::assess(draft, &observed, &mapping, &resolver).expect("full coverage");
    assert_eq!(choices.eligible(), &[ICE]);
    assert!(choices.mark_missing(GOLD).is_err());
    assert!(choices.mark_missing(ICE).is_ok());
}
