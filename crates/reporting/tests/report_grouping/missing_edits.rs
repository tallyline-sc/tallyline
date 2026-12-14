// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reassessment after a Draft or its reference data changes.

use super::{GOLD, NOW};
use crate::{shop, support};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_recognition::api::model::{
    NameDecision, Scan, ScrollPage, ScrollThumb, ShopReading, TerminalResolutionSettings,
};
use tallyline_recognition::api::{StitchingService, TerminalResolver};
use tallyline_reporting::api::model::{
    MissingDecisions, MissingRecheck, MissingRefusal, ScanForGrouping,
};
use tallyline_reporting::api::{MissingReview, ReportGrouper};
use tallyline_shared_kernel::api::model::{
    CommodityId, TerminalId, Timestamp, TradeSide, UexEnvironment,
};

#[test]
fn r_val_5_q_decision__loss_of_the_current_reference_revokes_without_automatic_revival() {
    let source = super::source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let shop = shop::expanded().expect("synthetic shop");
    let stitched = super::stitch(&shop, source).expect("stitched page");
    let review = super::assess(draft, &stitched).expect("complete page");
    let selected = review.mark_missing(GOLD).expect("eligible Gold");
    let snapshot = support::snapshot(UexEnvironment::Live).expect("LIVE reference");
    let mapping = EnvironmentMapping::default();
    let recheck = |marks: &MissingDecisions, now| {
        let resolver = TerminalResolver::new(&snapshot, now, TerminalResolutionSettings::default());
        marks
            .recheck(draft, &stitched, &mapping, &resolver)
            .expect("same Draft")
    };
    for now in [
        Timestamp::from_seconds(949),
        Timestamp::from_seconds(9_000_000),
    ] {
        let MissingRecheck {
            decisions: remaining,
            revoked,
        } = recheck(&selected, now);
        assert!(remaining.marked().next().is_none());
        assert_eq!(revoked, [(GOLD, MissingRefusal::Unavailable)]);
        let MissingRecheck {
            decisions: restored,
            revoked,
        } = recheck(&remaining, NOW);
        assert!(restored.marked().next().is_none());
        assert!(revoked.is_empty());
    }
}

#[test]
fn r_val_5_q_decision__a_join_keeps_valid_choices_and_revokes_possible_observations() {
    let first = super::source(1).expect("scan source");
    let next = super::source(2).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![first])
        .expect("first group");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let clear = shop::expanded().expect("synthetic shop");
    let review = super::assess(draft, &super::stitch(&clear, first).expect("stitched page"))
        .expect("complete page");
    let selected = review.mark_missing(GOLD).expect("eligible Gold");
    let joined = ReportGrouper::default()
        .group(vec![first, next])
        .expect("joined group");
    let draft = crate::existing(1, &joined[0]).expect("Draft");
    let snapshot = support::snapshot(UexEnvironment::Live).expect("LIVE reference");
    let mapping = EnvironmentMapping::default();
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let top = ScrollPage::new(
        first.capture(),
        first.instant(),
        ScrollThumb::new(0, 50, 100),
    );
    let end = ScrollPage::new(
        next.capture(),
        next.instant(),
        ScrollThumb::new(50, 100, 100),
    );
    let check = |shop: &ShopReading, names: &[NameDecision]| {
        let pages = [
            Scan::new(end, shop, names).expect("last page"),
            Scan::new(top, &clear, &[]).expect("first page"),
        ];
        let group = StitchingService::new(TradeSide::Buy)
            .stitch(&pages)
            .expect("two pages");
        selected
            .recheck(draft, &group, &mapping, &resolver)
            .expect("same Draft")
    };
    let MissingRecheck {
        decisions: unchanged,
        revoked,
    } = check(&clear, &[]);
    assert_eq!(unchanged.marked().collect::<Vec<_>>(), [GOLD]);
    assert!(revoked.is_empty());
    for card in [
        shop::with_card(90.).expect("synthetic shop"),
        shop::with_card(105.).expect("synthetic shop"),
    ] {
        for name in [
            NameDecision::Unique(GOLD),
            NameDecision::Ambiguous(vec![GOLD]),
            NameDecision::Unmatched,
        ] {
            let MissingRecheck {
                decisions: remaining,
                revoked,
            } = check(&card, &[name]);
            assert!(remaining.marked().next().is_none());
            assert_eq!(revoked, [(GOLD, MissingRefusal::PossibleObservation)]);
        }
    }
}

#[test]
fn r_val_5_q_decision__another_launcher_channel_cannot_reuse_live_choices_even_on_the_same_host() {
    let source = super::source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let clear = shop::expanded().expect("synthetic shop");
    let group = super::stitch(&clear, source).expect("stitched page");
    let original = super::assess(
        crate::existing(1, &groups[0]).expect("editable Draft"),
        &group,
    )
    .expect("full coverage");
    let selected = original.mark_missing(GOLD).expect("eligible Gold");
    let changed = ScanForGrouping::new(
        source.capture(),
        Some(TerminalId(11)),
        Some(TradeSide::Buy),
        GameEnvironment::Hotfix,
        source.instant(),
    )
    .expect("valid scan");
    let groups = ReportGrouper::default()
        .group(vec![changed])
        .expect("Hotfix group");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let snapshot = support::snapshot(UexEnvironment::Live).expect("LIVE reference");
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let mapping = EnvironmentMapping::default();
    let MissingRecheck {
        decisions: remaining,
        revoked,
    } = selected
        .recheck(draft, &group, &mapping, &resolver)
        .expect("same Draft");
    assert!(remaining.marked().next().is_none());
    assert_eq!(revoked, [(GOLD, MissingRefusal::IdentityChanged)]);
    assert!(remaining.mark_missing(GOLD).is_ok());
}

#[test]
fn r_val_5_q_decision__a_new_choice_cannot_keep_a_disproved_earlier_mark() {
    const ICE: CommodityId = CommodityId(43);
    let source = super::source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let snapshot = support::listed(
        UexEnvironment::Live,
        TradeSide::Buy,
        &[(ICE, "Ice", "ICE"), (GOLD, "Gold", "GOLD")],
    )
    .expect("Buy catalogue");
    let mapping = EnvironmentMapping::default();
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let clear = shop::expanded().expect("synthetic shop");
    let original = MissingReview::assess(
        draft,
        &super::stitch(&clear, source).expect("stitched page"),
        &mapping,
        &resolver,
    )
    .expect("full coverage");
    let selected = original.mark_missing(GOLD).expect("eligible Gold");
    let both = selected.mark_missing(ICE).expect("eligible Ice");
    let card = shop::with_card(90.).expect("synthetic shop");
    let names = [NameDecision::Unique(GOLD)];
    let observed = StitchingService::new(TradeSide::Buy)
        .stitch(&[Scan::new(super::page(source), &card, &names).expect("complete card")])
        .expect("single page");
    let latest =
        MissingReview::assess(draft, &observed, &mapping, &resolver).expect("full coverage");
    assert_eq!(latest.eligible(), &[ICE]);
    let MissingRecheck { decisions, .. } = selected
        .recheck(draft, &observed, &mapping, &resolver)
        .expect("same Draft");
    assert_eq!(
        decisions
            .mark_missing(ICE)
            .expect("eligible Ice")
            .marked()
            .collect::<Vec<_>>(),
        [ICE]
    );
    assert!(decisions.mark_missing(GOLD).is_err());
    let MissingRecheck {
        decisions: remaining,
        revoked,
    } = both
        .recheck(draft, &observed, &mapping, &resolver)
        .expect("same Draft");
    assert_eq!(remaining.marked().collect::<Vec<_>>(), [ICE]);
    assert_eq!(revoked, [(GOLD, MissingRefusal::PossibleObservation)]);
}

#[test]
fn r_val_5_q_decision__a_mapping_change_cannot_reuse_live_priors_for_ptu() {
    let source = super::source(1).expect("scan source");
    let groups = ReportGrouper::default()
        .group(vec![source])
        .expect("single capture");
    let draft = crate::existing(1, &groups[0]).expect("editable Draft");
    let clear = shop::expanded().expect("synthetic shop");
    let group = super::stitch(&clear, source).expect("stitched page");
    let selected = super::assess(draft, &group)
        .expect("full coverage")
        .mark_missing(GOLD)
        .expect("eligible Gold");
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    for channel in [UexEnvironment::Live, UexEnvironment::Ptu] {
        let snapshot = support::snapshot(channel).expect("reference");
        let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
        let checked = selected
            .recheck(draft, &group, &mapping, &resolver)
            .expect("same Draft");
        assert_eq!(checked.revoked, [(GOLD, MissingRefusal::Unavailable)]);
        assert!(checked.decisions.eligible().is_empty());
        assert!(checked.decisions.mark_missing(GOLD).is_err());
    }
}
