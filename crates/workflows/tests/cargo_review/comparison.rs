// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Eligibility of two queued shop previews for a local comparison.

#[path = "queue_review.rs"]
mod review;

use super::fixture;
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSettings, FileArrival, FolderEvidence, ImportedCapture,
    LocalResolution,
};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::{Endpoint, GameVersions, ReferenceDataRefreshed};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp, TradeSide, UexEnvironment};
use tallyline_workflows::api::CaptureQueue;
use tallyline_workflows::api::model::{
    LocationHints, NameDecision, ReadingIssue, ShopField, ShopPreviewRow,
};

const TERMINAL: TerminalId = TerminalId(11);

fn image(seed: u8, at: Timestamp) -> ImportedCapture {
    let time = CaptureTime::from_resolution(
        Some(LocalResolution::Unique(at)),
        at,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    timed_image(seed, time)
}

fn timed_image(seed: u8, time: CaptureTime) -> ImportedCapture {
    ImportedCapture::from_folder(
        CaptureOrigin {
            id: fixture::capture(seed),
            time,
        },
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        },
        &EnvironmentMapping::default(),
    )
}

fn queue() -> Result<CaptureQueue, tallyline_game::api::model::ObservationError> {
    let mut queue = CaptureQueue::default();
    queue.observe(&ReferenceDataRefreshed {
        endpoint: Endpoint::GameVersions,
        fetched_at: fixture::NOW,
        game_versions: Some(GameVersions {
            live: "4.9".to_owned(),
            ptu: None,
        }),
    })?;
    Ok(queue)
}

fn row(side: Option<TradeSide>) -> ShopPreviewRow {
    ShopPreviewRow {
        side,
        commodity: ShopField {
            value: NameDecision::Unique(fixture::IRON),
            regions: vec![],
        },
        sizes: ShopField::default(),
        price: ShopField {
            value: Err(ReadingIssue::Missing),
            regions: vec![],
        },
        quantity: ShopField {
            value: Err(ReadingIssue::Missing),
            regions: vec![],
        },
    }
}

#[test]
fn the_chosen_terminal_must_be_a_checked_candidate_for_this_queue_destination() {
    use tallyline_workflows::api::model::{Assortment, ShopPreview, ShopTerminals};

    let mut queue = queue().unwrap();
    let id = fixture::capture(1);
    queue.admit(image(1, fixture::NOW));
    let snapshot = fixture::prices().unwrap();
    let preview = ShopPreview::from(
        [fixture::IRON, fixture::ARGON, fixture::ALUMINUM]
            .map(|good| {
                let mut item = row(Some(TradeSide::Buy));
                item.commodity.value = NameDecision::Unique(good);
                item
            })
            .to_vec(),
    );
    let hints = LocationHints::Candidates(vec![TERMINAL]);
    let checked = ShopTerminals::assess(id, &snapshot, fixture::NOW, &hints, &preview).unwrap();
    queue.admit(image(3, fixture::NOW));
    assert!(
        queue
            .reviewed_shop_source(fixture::capture(3), &checked, TERMINAL)
            .is_none()
    );
    assert!(matches!(
        ShopTerminals::assess(
            id,
            &snapshot,
            fixture::NOW,
            &LocationHints::LimitExceeded,
            &preview
        ),
        Err(tallyline_workflows::api::model::ShopTerminalRefusal::LimitExceeded)
    ));
    let [only] = checked.candidates() else {
        panic!("one terminal");
    };
    assert_eq!(
        only.assessment(),
        &Assortment::LocationAssortmentMismatch(vec![fixture::IRON])
    );
    assert!(
        queue
            .reviewed_shop_source(id, &checked, TerminalId(12))
            .is_none()
    );
    let selected = queue.reviewed_shop_source(id, &checked, TERMINAL).unwrap();
    assert_eq!(selected.terminal(), TERMINAL);
    assert_eq!(selected.side(), TradeSide::Buy);
    let ptu = ImportedCapture::from_folder(
        image(2, fixture::NOW).origin(),
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        },
        &EnvironmentMapping::default().with_environment(GameEnvironment::Live, UexEnvironment::Ptu),
    );
    queue.admit(ptu);
    assert!(
        queue
            .reviewed_shop_source(ptu.origin().id, &checked, TERMINAL)
            .is_none()
    );
}

#[test]
fn the_same_channel_and_capture_cannot_replace_the_users_original_assignment() {
    let automatic = image(1, fixture::NOW);
    let id = automatic.origin().id;
    let pending = ImportedCapture::from_folder(
        automatic.origin(),
        FolderEvidence::default(),
        &EnvironmentMapping::default(),
    );
    let mut queue = queue().unwrap();
    queue.admit(pending);
    let choice = queue
        .prepare_assignment(id, GameEnvironment::Live, &EnvironmentMapping::default())
        .unwrap();
    let chosen = choice.chosen();
    queue.confirm_assignment(choice).unwrap();
    let source = queue
        .shop_source(
            id,
            &LocationHints::Candidates(vec![TERMINAL]),
            &[row(Some(TradeSide::Buy))],
        )
        .unwrap();
    assert!(source.matches_import(chosen));
    assert!(!source.matches_import(pending));
    assert!(!source.matches_import(automatic));
}

#[test]
fn comparison_keeps_queue_order_and_includes_exactly_ten_minutes() {
    let mut queue = queue().unwrap();
    let later = image(1, Timestamp::from_seconds(1_600));
    queue.admit(later);
    queue.admit(image(2, fixture::NOW));
    queue.admit(image(3, Timestamp::from_millis(1_600_001)));
    let location = LocationHints::Candidates(vec![TERMINAL]);
    let rows = [row(Some(TradeSide::Buy))];
    let source = |seed| {
        queue
            .shop_source(fixture::capture(seed), &location, &rows)
            .expect("ready shop")
    };
    let first = source(1);
    let earlier = source(2);
    assert!(first.matches_import(later));
    assert!(!first.matches_import(image(1, fixture::NOW)));
    assert!(!first.matches_import(image(2, Timestamp::from_seconds(1_600))));
    assert_eq!(first.capture(), later.origin().id);
    assert_eq!(first.time(), later.origin().time);
    assert_eq!(first.number(), 1);
    assert_eq!(earlier.number(), 2);
    assert_eq!(first.terminal(), TERMINAL);
    assert_eq!(first.side(), TradeSide::Buy);
    assert_eq!(first.channel(), GameEnvironment::Live);
    assert_eq!(first.environment(), UexEnvironment::Live);
    assert!(first.can_compare(earlier));
    assert!(earlier.can_compare(first));
    assert!(!earlier.can_compare(source(3)));
    assert!(!first.can_compare(first));
}

#[test]
fn comparison_requires_a_ready_capture_with_a_certain_origin() {
    let seen = image(1, fixture::NOW);
    let location = LocationHints::Candidates(vec![TERMINAL]);
    let rows = [row(Some(TradeSide::Sell))];
    let mut waiting = CaptureQueue::default();
    waiting.admit(seen);
    assert!(
        waiting
            .shop_source(seen.origin().id, &location, &rows)
            .is_none()
    );
    let mut queue = queue().unwrap();
    let pending = ImportedCapture::from_folder(
        seen.origin(),
        FolderEvidence::default(),
        &EnvironmentMapping::default(),
    );
    queue.admit(pending);
    let uncertain = CaptureTime::from_resolution(
        None,
        fixture::NOW,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    queue.admit(ImportedCapture::from_folder(
        CaptureOrigin {
            id: fixture::capture(2),
            time: uncertain,
        },
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        },
        &EnvironmentMapping::default(),
    ));
    for seed in [1, 2, 3] {
        assert!(
            queue
                .shop_source(fixture::capture(seed), &location, &rows)
                .is_none(),
            "{seed}"
        );
    }
}

#[test]
fn a_confirmed_capture_time_dates_and_groups_only_the_committed_choice() {
    use tallyline_capture::api::model::{CaptureTimeSource, FolderAssignment};
    use tallyline_game::api::model::VersionAtCapture;

    let id = fixture::capture(1);
    let shown = Timestamp::from_millis(1_000_001);
    let origin = CaptureOrigin {
        id,
        time: CaptureTime::from_resolution(
            None,
            shown,
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ),
    };
    let mapping = EnvironmentMapping::default();
    let pending = ImportedCapture::from_folder(origin, FolderEvidence::default(), &mapping);
    assert!(pending.confirm_time(shown).is_none());
    let mut queue = queue().expect("version history");
    queue.admit(pending);
    assert!(queue.prepare_time(id, shown).is_none());
    queue
        .assign(id, GameEnvironment::Live, &mapping)
        .expect("channel");
    queue.admit(image(2, Timestamp::from_seconds(400)));
    queue.admit(image(3, Timestamp::from_millis(399_999)));
    assert!(
        queue
            .prepare_time(id, Timestamp::from_millis(1_000_002))
            .is_none()
    );
    let unchanged = queue
        .prepare_time(id, shown)
        .expect("confirm displayed time");
    assert_eq!(unchanged.chosen().origin().time.timestamp(), shown);
    let earlier = queue.prepare_time(id, fixture::NOW).expect("earlier time");
    let confirmed = earlier.chosen();
    assert_eq!(confirmed.assignment(), earlier.expected().assignment());
    let mut waiting = CaptureQueue::default();
    waiting.admit(earlier.expected());
    assert!(waiting.prepare_time(id, shown).is_none());
    let location = LocationHints::Candidates(vec![TERMINAL]);
    let rows = [row(Some(TradeSide::Sell))];
    assert!(queue.shop_source(id, &location, &rows).is_none());
    queue.confirm_assignment(earlier).expect("saved choice");
    assert!(queue.confirm_assignment(unchanged).is_err());
    assert!(queue.prepare_time(id, fixture::NOW).is_none());
    let Some(FolderAssignment::Ready(ready)) = queue.entries().next() else {
        panic!("the confirmed capture remains first");
    };
    assert!(matches!(ready.version(), VersionAtCapture::Certain(_)));
    let selected = queue
        .shop_source(id, &location, &rows)
        .expect("confirmed shop");
    assert!(selected.matches_import(confirmed));
    assert_eq!(selected.time().source(), CaptureTimeSource::User);
    assert_eq!(selected.time().timestamp(), fixture::NOW);
    let other = queue
        .shop_source(fixture::capture(2), &location, &rows)
        .expect("other shop");
    assert!(selected.can_compare(other), "exactly ten minutes apart");
    let outside = queue
        .shop_source(fixture::capture(3), &location, &rows)
        .expect("outside the window");
    assert!(!selected.can_compare(outside), "one millisecond too far");
}

#[test]
fn comparison_needs_one_terminal_and_one_side_across_the_whole_shop() {
    let mut queue = queue().unwrap();
    queue.admit(image(1, fixture::NOW));
    let id = fixture::capture(1);
    let buy = Some(TradeSide::Buy);
    for location in [
        LocationHints::Unknown,
        LocationHints::Unavailable,
        LocationHints::LimitExceeded,
        LocationHints::Candidates(vec![]),
        LocationHints::Candidates(vec![TerminalId(0)]),
        LocationHints::Candidates(vec![TERMINAL, TerminalId(12)]),
    ] {
        assert!(
            queue.shop_source(id, &location, &[row(buy)]).is_none(),
            "{location:?}"
        );
    }
    let location = LocationHints::Candidates(vec![TERMINAL]);
    assert!(queue.shop_source(id, &location, &[]).is_none());
    assert!(queue.shop_source(id, &location, &[row(None)]).is_none());
    for other in [None, Some(TradeSide::Sell)] {
        assert!(
            queue
                .shop_source(id, &location, &[row(buy), row(other)])
                .is_none()
        );
    }
    assert!(
        queue
            .shop_source(id, &location, &[row(buy), row(buy)])
            .is_some()
    );
}

#[test]
fn terminal_side_channel_and_frozen_target_must_each_agree() {
    let mut queue = queue().unwrap();
    queue.admit(image(1, fixture::NOW));
    queue.admit(image(2, fixture::NOW));
    for (seed, channel, target) in [
        (3, GameEnvironment::Hotfix, UexEnvironment::Live),
        (4, GameEnvironment::Live, UexEnvironment::Ptu),
    ] {
        queue.admit(ImportedCapture::from_folder(
            image(seed, fixture::NOW).origin(),
            FolderEvidence {
                from_path: Some(channel),
                ..FolderEvidence::default()
            },
            &EnvironmentMapping::default().with_environment(channel, target),
        ));
    }
    let source = |seed, terminal, side| {
        queue
            .shop_source(
                fixture::capture(seed),
                &LocationHints::Candidates(vec![terminal]),
                &[row(Some(side))],
            )
            .expect("one eligible page")
    };
    let first = source(1, TERMINAL, TradeSide::Buy);
    assert!(!first.can_compare(source(2, TerminalId(12), TradeSide::Buy)));
    assert!(!first.can_compare(source(2, TERMINAL, TradeSide::Sell)));
    assert!(!first.can_compare(source(3, TERMINAL, TradeSide::Buy)));
    let reassigned = source(4, TERMINAL, TradeSide::Buy);
    assert_eq!(reassigned.environment(), UexEnvironment::Ptu);
    assert!(!first.can_compare(reassigned));
}

#[test]
fn a_bottom_name_needs_a_clear_block_even_when_the_lower_border_is_off_screen() -> Result<(), String>
{
    use super::pyro_gateway::shop_ink::{bottom_page, page};
    use tallyline_shared_kernel::api::model::CommodityId;

    let mut queue = queue().unwrap();
    let location = LocationHints::Candidates(vec![TERMINAL]);
    let full = page(&[], "IN STOCK x")?;
    let at = |queue: &mut CaptureQueue, seed| {
        queue.admit(image(seed, fixture::NOW));
        queue
            .shop_preview_source(fixture::capture(seed), &location, &full)
            .unwrap()
    };
    let first = at(&mut queue, 1);
    let second = at(&mut queue, 2);
    let edge = bottom_page(None)?;
    assert_eq!(edge.local_rows().len(), 1);
    assert_eq!(
        edge.local_rows()[0].commodity.value.unique(),
        Some(fixture::IRON)
    );
    let pair = first.continuity(&edge, second, &full).unwrap();
    assert_eq!(pair.partial_only(), &[CommodityId(42)]);
    let cropped = bottom_page(Some("ORE"))?;
    let pair = first.continuity(&cropped, second, &full).unwrap();
    assert!(pair.partial_only().is_empty());
    assert!(pair.name_uncertainty().clipped);
    Ok(())
}

#[test]
fn an_edge_name_is_only_a_gap_hint_until_a_whole_card_names_the_same_good() -> Result<(), String> {
    use super::pyro_gateway::shop_ink::{edge_page, page};

    let mut queue = queue().unwrap();
    for seed in 1..=2 {
        queue.admit(image(seed, fixture::NOW));
    }
    let partial = edge_page("IRON", 127.)?;
    let full = page(&[], "IN STOCK x")?;
    let location = LocationHints::Candidates(vec![TERMINAL]);
    let first = queue
        .shop_preview_source(fixture::capture(1), &location, &partial)
        .unwrap();
    let second = queue
        .shop_preview_source(fixture::capture(2), &location, &full)
        .unwrap();
    let pair = first.continuity(&partial, second, &partial).unwrap();
    assert_eq!(pair.partial_only(), &[fixture::IRON]);
    assert!(!pair.name_uncertainty().clipped);
    assert!(partial.candidates().is_empty());
    assert!(partial.reading().unwrap().numbers().is_empty());
    for (a, b) in [(&full, &partial), (&partial, &full)] {
        let covered = first.continuity(a, second, b).unwrap();
        assert!(covered.partial_only().is_empty());
    }
    let excluded = page(&[], "IN STOCK +")?;
    assert!(excluded.candidates().is_empty());
    assert!(
        first
            .continuity(&partial, second, &excluded)
            .unwrap()
            .partial_only()
            .is_empty()
    );
    let wrong_band = edge_page("IRON", 172.)?;
    let unreadable = first.continuity(&wrong_band, second, &wrong_band).unwrap();
    assert!(unreadable.partial_only().is_empty());
    assert!(unreadable.name_uncertainty().clipped);
    Ok(())
}

#[test]
fn continuity_uses_original_ids_and_requires_touching_intervals_and_an_open_section() {
    use super::pyro_gateway::shop_ink::page;
    use tallyline_workflows::api::model::{ScrollCoverage, ScrollGap};

    let mut queue = queue().unwrap();
    for seed in 1..=3 {
        queue.admit(image(seed, fixture::NOW));
    }
    let top = page(&[(38, 160)], "IN STOCK x").unwrap();
    let bottom = page(&[(160, 282)], "SHOP QUANTITY").unwrap();
    assert!(bottom.local_rows().is_empty());
    assert_eq!(bottom.candidates().len(), 1);
    let at = |seed, preview: &tallyline_workflows::api::model::ShopPreview| {
        queue
            .shop_source(
                fixture::capture(seed),
                &LocationHints::Candidates(vec![TERMINAL]),
                preview.candidates(),
            )
            .unwrap()
    };
    let first = at(3, &top);
    let second = at(1, &bottom);
    let joined = second.continuity(&bottom, first, &top).unwrap();
    assert_eq!(joined.scroll(), &ScrollCoverage::Complete);
    assert!(joined.continues(second.capture()));
    assert!(!joined.continues(first.capture()));
    let closed =
        super::pyro_gateway::shop_ink::bottom_preview("OUT OF STOCK +", 20., None).unwrap();
    assert_eq!(closed.thumb(), top.thumb());
    let disputed = first.continuity(&closed, second, &bottom).unwrap();
    assert!(!disputed.continues(second.capture()));
    assert!(first.continuity(&top, first, &top).is_none());
    let short = page(&[(48, 159)], "IN STOCK x").unwrap();
    let inset = page(&[(160, 272)], "SHOP QUANTITY").unwrap();
    let separate = first.continuity(&short, second, &inset).unwrap();
    assert_eq!(
        separate.scroll(),
        &ScrollCoverage::Gaps(vec![
            ScrollGap::Before(first.capture()),
            ScrollGap::Between(first.capture(), second.capture()),
            ScrollGap::After(second.capture()),
        ])
    );
    assert!(!separate.continues(second.capture()));
    for (intervals, heading) in [
        (&[(38, 160)][..], "IN STOCK"),
        (&[(160, 282)], "IN STOCK x"),
        (&[], "IN STOCK x"),
    ] {
        let other = page(intervals, heading).unwrap();
        let pair = first.continuity(&other, second, &bottom).unwrap();
        assert!(!pair.continues(second.capture()), "{heading} {intervals:?}");
        if intervals.is_empty() {
            assert_eq!(pair.scroll(), &ScrollCoverage::Unknown);
        }
    }
}

#[test]
fn an_expired_capture_needs_a_separate_decision_only_beyond_the_exact_day() {
    use tallyline_workflows::api::model::{CaptureTimeCheck, CaptureTimeLimit};

    let at = Timestamp::from_seconds(9);
    let cutoff = Timestamp::from_millis(86_409_000);
    let late = Timestamp::from_millis(86_409_001);
    let ordinary = CaptureTimeCheck::Current;
    assert_eq!(ordinary.validate(at, cutoff), Ok(()));
    assert_eq!(ordinary.validate(at, late), Err(CaptureTimeLimit::Expired));
    let warned = CaptureTimeCheck::AcceptExpired(at);
    assert_eq!(warned.validate(at, late), Ok(()));
    assert_eq!(
        warned.validate(Timestamp::from_seconds(8), late),
        Err(CaptureTimeLimit::Expired)
    );
    let future = Timestamp::from_millis(86_409_002);
    for check in [ordinary, warned] {
        assert_eq!(check.validate(future, late), Err(CaptureTimeLimit::Future));
    }
}
