// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive review of corrected images with their original queue identities.

use super::super::pyro_gateway::shop_ink::page;
use super::{TERMINAL, fixture, image, queue};
use std::sync::Arc;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_workflows::api::model::{
    CheckedShop, LocationHints, NameDecision, SelectedShop, ShopPreview,
};

fn select(
    queue: &mut tallyline_workflows::api::CaptureQueue,
    seed: u8,
    snapshot: &Arc<ReferenceSnapshot>,
    preview: impl Into<Arc<ShopPreview>>,
) -> Result<SelectedShop, String> {
    select_at(queue, seed, snapshot, preview.into(), fixture::NOW)
}

fn select_at(
    queue: &mut tallyline_workflows::api::CaptureQueue,
    seed: u8,
    snapshot: &Arc<ReferenceSnapshot>,
    preview: Arc<ShopPreview>,
    time: tallyline_shared_kernel::api::model::Timestamp,
) -> Result<SelectedShop, String> {
    queue.admit(image(seed, time));
    select_queued(queue, seed, snapshot, preview)
}

fn select_queued(
    queue: &mut tallyline_workflows::api::CaptureQueue,
    seed: u8,
    snapshot: &Arc<ReferenceSnapshot>,
    preview: Arc<ShopPreview>,
) -> Result<SelectedShop, String> {
    let capture = fixture::capture(seed);
    let checked = CheckedShop::assess(
        capture,
        Arc::clone(snapshot),
        fixture::NOW,
        &LocationHints::Candidates(vec![TERMINAL]),
        preview,
    )
    .map_err(|error| format!("terminal assessment {error:?}"))?;
    queue
        .select_shop(capture, &Arc::new(checked), TERMINAL)
        .ok_or_else(|| "missing terminal choice".into())
}

#[path = "draft_versions.rs"]
mod draft_versions;
#[path = "numbered_names.rs"]
mod numbered_names;
#[path = "panel_copies.rs"]
mod panel_copies;
#[path = "worksheet.rs"]
mod worksheet;

#[test]
fn two_readings_of_one_panel_pair_cannot_supply_different_captures() -> Result<(), String> {
    use super::super::pyro_gateway::shop_ink::{Numbers, captured};
    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let (panels, reading) = captured(1, (38, 160), "IN STOCK x", &snapshot)?;
    let first = select(&mut queue, 1, &snapshot, reading)?;
    let reread = ShopPreview::read_capture(
        fixture::capture(2),
        panels,
        &snapshot,
        &mut Numbers("IN STOCK x"),
    )
    .ok_or("second reading")?;
    let second = select(&mut queue, 2, &snapshot, reread)?;
    assert!(first.review_with(&second, fixture::NOW).is_none());
    Ok(())
}

#[test]
fn three_pages_use_successive_capture_times_and_keep_scroll_order() -> Result<(), String> {
    use std::time::Duration;
    use tallyline_reporting::api::model::GroupingWindow;
    use tallyline_shared_kernel::api::model::Timestamp;

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let mut at = |seed, minute: u64, interval, title| {
        let time = Timestamp::from_seconds(1_000 + minute * 60);
        select_at(
            &mut queue,
            seed,
            &snapshot,
            Arc::new(page(&[interval], title)?),
            time,
        )
    };
    let bottom = at(1, 0, (200, 282), "SHOP QUANTITY")?;
    let top = at(2, 18, (38, 119), "IN STOCK x")?;
    let middle = at(3, 9, (119, 200), "SHOP QUANTITY")?;
    let now = Timestamp::from_seconds(2_080);
    assert!(top.review_with(&bottom, now).is_none());
    let pages = [&bottom, &top, &middle];
    let group =
        SelectedShop::review_group(&pages, GroupingWindow::default(), now).ok_or("time chain")?;
    assert_eq!(
        group.pages(),
        &[
            fixture::capture(2),
            fixture::capture(3),
            fixture::capture(1)
        ]
    );
    let [iron] = group.observations() else {
        return Err("one commodity".into());
    };
    let sources: Vec<_> = iron
        .cards()
        .iter()
        .map(|card| card.source().capture())
        .collect();
    assert_eq!(sources, group.pages());
    let short = GroupingWindow::new(Duration::from_secs(539)).unwrap();
    assert!(SelectedShop::review_group(&pages, short, now).is_none());
    let duplicate = [&top, &middle, &middle, &bottom];
    assert!(SelectedShop::review_group(&duplicate, GroupingWindow::default(), now).is_none());
    Ok(())
}

#[test]
fn the_same_reading_cannot_supply_two_different_images() -> Result<(), String> {
    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let preview = Arc::new(page(&[(38, 160)], "IN STOCK x")?);
    let first = select(&mut queue, 1, &snapshot, Arc::clone(&preview))?;
    let second = select(&mut queue, 2, &snapshot, preview)?;
    assert!(first.review_with(&second, fixture::NOW).is_none());
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_rows__a_group_keeps_the_scroll_order_and_each_original_reading() -> Result<(), String>
{
    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let lower = select(
        &mut queue,
        1,
        &snapshot,
        page(&[(160, 282)], "SHOP QUANTITY")?,
    )?;
    let upper = select(&mut queue, 2, &snapshot, page(&[(38, 160)], "IN STOCK x")?)?;
    let group = lower.review_with(&upper, fixture::NOW).unwrap();
    assert_eq!(group.pages(), &[fixture::capture(2), fixture::capture(1)]);
    let [iron] = group.observations() else {
        panic!("one commodity")
    };
    assert_eq!(iron.name(), &NameDecision::Unique(fixture::IRON));
    let [top, bottom] = iron.cards() else {
        panic!("two complete sources")
    };
    assert_eq!(top.source().capture(), fixture::capture(2));
    assert_eq!(bottom.source().capture(), fixture::capture(1));
    assert_eq!(top.numbers().literal_quantity(), Ok("0".parse().unwrap()));
    assert_eq!(
        bottom.numbers().literal_price(),
        Ok("2800".parse().unwrap())
    );
    assert!(upper.review_with(&upper, fixture::NOW).is_none());
    let other = select(
        &mut queue,
        3,
        &Arc::new(fixture::snapshot()?),
        page(&[(38, 160)], "IN STOCK x")?,
    )?;
    assert!(lower.review_with(&other, fixture::NOW).is_none());
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_coverage__a_gap_withholds_a_leading_card_without_losing_the_group()
-> Result<(), String> {
    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let lower = select(
        &mut queue,
        1,
        &snapshot,
        page(&[(161, 282)], "SHOP QUANTITY")?,
    )?;
    let upper = select(&mut queue, 2, &snapshot, page(&[(38, 160)], "IN STOCK x")?)?;
    let group = lower.review_with(&upper, fixture::NOW).unwrap();
    assert!(group.possibly_incomplete());
    let [iron] = group.observations() else {
        panic!("one commodity")
    };
    let [top] = iron.cards() else {
        panic!("only the local heading qualifies")
    };
    assert_eq!(top.source().capture(), fixture::capture(2));
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_rows__only_checked_name_choices_join_their_original_cards() -> Result<(), String> {
    use super::super::pyro_gateway::{WrappedNames, public_shop};
    use tallyline_workflows::api::model::ShopChoice::{Excluded, Pending, Selected};

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let input = || {
        Arc::new(
            ShopPreview::read_capture(
                fixture::capture(1),
                Arc::new(public_shop().unwrap()),
                &snapshot,
                &mut WrappedNames,
            )
            .unwrap(),
        )
    };
    let preview = input();
    let first = select(&mut queue, 1, &snapshot, Arc::clone(&preview))?;
    let (_, second) =
        super::super::pyro_gateway::shop_ink::captured(2, (38, 160), "IN STOCK x", &snapshot)?;
    let second = select(&mut queue, 2, &snapshot, second)?;
    let resolve = |choices: [tallyline_workflows::api::model::ShopChoice; 2]| {
        first.clone().with_choices(&preview, choices.into())
    };
    assert!(first.review_with(&second, fixture::NOW).is_none());
    assert!(
        resolve([Selected(fixture::IRON), Pending])
            .unwrap()
            .review_with(&second, fixture::NOW)
            .is_none()
    );
    assert!(resolve([Excluded, Selected(fixture::ARGON)]).is_none());
    assert!(
        first
            .clone()
            .with_choices(&input(), [Excluded, Excluded].into())
            .is_none()
    );
    let worksheet = |shop: &SelectedShop| {
        SelectedShop::worksheet(
            &[shop, &second],
            tallyline_reporting::api::model::GroupingWindow::default(),
            fixture::NOW,
        )
        .ok_or("checked worksheet")
    };
    let repeated = resolve([Selected(fixture::IRON); 2]).unwrap();
    let mut blocked = worksheet(&repeated)?;
    assert!(blocked.draft_evidence().is_none());
    assert_eq!(blocked.review().repeated_cards(), &[fixture::IRON]);
    let first_card = blocked.review().observations()[0].cards()[0].source();
    assert!(!blocked.choose_stock(fixture::IRON, first_card));
    let chosen = resolve([Excluded, Selected(fixture::IRON)]).unwrap();
    let group = chosen.review_with(&second, fixture::NOW).unwrap();
    let [iron] = group.observations() else {
        panic!("only the selected identity")
    };
    assert_eq!(iron.name(), &NameDecision::Unique(fixture::IRON));
    assert_eq!(iron.cards().len(), 2);
    let selected = iron
        .cards()
        .iter()
        .find(|card| card.source().capture() == fixture::capture(1))
        .unwrap();
    assert_eq!(
        selected.numbers().literal_quantity(),
        Ok("4".parse().unwrap())
    );
    assert_eq!(selected.position(), 3);
    let original = preview
        .candidate_at(selected.source().card_index())
        .ok_or("source card")?;
    assert!(std::ptr::eq(original, &preview.candidates()[1]));
    assert!(preview.candidate_at(usize::MAX).is_none());
    let mut sheet = worksheet(&chosen)?;
    assert!(sheet.choose_stock(fixture::IRON, selected.source()));
    let evidence = sheet.draft_evidence().ok_or("completed selection")?;
    let page = evidence
        .pages()
        .iter()
        .find(|page| page.source().capture() == fixture::capture(1))
        .ok_or("capture with ambiguous names")?;
    let mut decisions = page.cards();
    let (removed, excluded, choice) = decisions.next().ok_or("excluded card")?;
    assert_eq!(excluded, &preview.candidates()[0]);
    assert!(matches!(choice, Excluded));
    check_excluded_readings(page, removed)?;
    let (index, retained, choice) = decisions.next().ok_or("included card")?;
    assert_eq!(page.numbers(index), Some(selected.numbers()));
    assert!(page.numbers(usize::MAX).is_none());
    let hidden = preview
        .reading()
        .and_then(|reading| reading.numbers().first())
        .ok_or("hidden card")?;
    assert!(page.numbers(hidden.card_index).is_none());
    let stored = evidence
        .stock(fixture::IRON)
        .and_then(|stock| stock.source())
        .ok_or("selection")?;
    assert_eq!(index, stored.card_index());
    assert_eq!(page.source().capture(), stored.capture());
    assert_eq!(retained, original);
    assert!(matches!(choice, Selected(id) if id == fixture::IRON));
    assert!(decisions.next().is_none());
    assert!(!sheet.choose_price(fixture::IRON, selected.source()));
    assert!(sheet.price(fixture::IRON).is_none());
    assert_eq!(
        sheet.stock(fixture::IRON).unwrap().value(),
        "4".parse().unwrap()
    );
    assert!(group.has_ambiguous_name());
    let excluded = resolve([Excluded, Excluded])
        .unwrap()
        .review_with(&second, fixture::NOW)
        .unwrap();
    assert_eq!(excluded.observations()[0].cards().len(), 1);
    Ok(())
}

fn check_excluded_readings(
    page: &tallyline_workflows::api::model::DraftPage,
    index: usize,
) -> Result<(), String> {
    use tallyline_workflows::api::model::{FieldMatch, NumericReading, PriceToken, ReadingIssue};
    let fields = page.numbers(index).ok_or("excluded evidence")?;
    assert_eq!(fields.card_index, index);
    assert_eq!(fields.literal_price(), Err(ReadingIssue::Multiple));
    let FieldMatch::Ambiguous(alternatives) = &fields.price else {
        return Err("both readings must remain available".into());
    };
    assert_eq!(alternatives.len(), 2);
    for (candidate, (price, left)) in alternatives.iter().zip([("2850", 330.), ("2950", 332.)]) {
        let PriceToken::AsRead(NumericReading::Candidates { raw, .. }) = &candidate.reading else {
            return Err("literal price evidence".into());
        };
        assert_eq!(*raw, Some(price.parse().map_err(|_| "fixture price")?));
        assert_eq!(candidate.corners[0], [left, 316.]);
    }
    Ok(())
}

#[test]
fn a_choice_on_a_hidden_leading_card_keeps_the_original_gap_evidence() -> Result<(), String> {
    use super::super::pyro_gateway;
    use tallyline_recognition::api::ShopDetector;
    use tallyline_recognition::api::model::{LayoutRefusal, ShopLines};
    use tallyline_shared_kernel::api::model::ImageRaster;
    use tallyline_workflows::api;
    use tallyline_workflows::api::model::ShopChoice;

    struct LeadingName;
    impl ShopDetector for LeadingName {
        fn read_shop(
            &mut self,
            _: &ImageRaster,
            lines: &mut ShopLines<'_>,
        ) -> Result<(), LayoutRefusal> {
            for y in [145., 291., 436., 583.] {
                lines.observe(
                    "SHOP QUANTITY",
                    [[280., y], [360., y], [360., y + 11.], [280., y + 11.]],
                )?;
            }
            lines.observe(
                "IRON",
                [[96., 286.], [176., 286.], [176., 297.], [96., 297.]],
            )?;
            lines.observe(
                "ORE",
                [[96., 303.], [176., 303.], [176., 314.], [96., 314.]],
            )
        }
    }

    let snapshot = Arc::new(fixture::prices().expect("terminal prices"));
    let panels = pyro_gateway::public_shop().ok_or("shop geometry")?;
    let preview = Arc::new(
        api::read_shop_preview(&panels, &snapshot, &mut LeadingName).ok_or("leading card")?,
    );
    let mut queue = queue().expect("local queue");
    let chosen = select(&mut queue, 1, &snapshot, Arc::clone(&preview))?
        .with_choices(&preview, [ShopChoice::Selected(fixture::IRON)].into())
        .ok_or("valid name selection")?;
    let separate = select(&mut queue, 2, &snapshot, page(&[], "IN STOCK x")?)?;
    let group = chosen.review_with(&separate, fixture::NOW).ok_or("group")?;
    let [iron] = group.observations() else {
        return Err("only local iron".into());
    };
    assert_eq!(iron.cards().len(), 1);
    assert!(
        group.has_ambiguous_name(),
        "a hidden card cannot settle its identity"
    );
    Ok(())
}
