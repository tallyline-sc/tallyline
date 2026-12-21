// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public shop raster with supplied card borders and transcribed line positions.

#[path = "shop_ink.rs"]
pub(super) mod shop_ink;

use super::fixture;
use tallyline_adapter_files::api as files;
use tallyline_adapter_files::api::model::{ImageIntake, ImageIntakeSettings};
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, DecimalPrices, GeometryProvenance, LayoutRefusal, ListViewport,
    LocationEvidence, NameDecision, NameEvidence, NumericProfile, PanelGeometry, PanelLimits,
    ScrollPage, ShopLines, SuppliedPanels,
};
use tallyline_recognition::api::{self as recognition, ShopDetector};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize, ImageRaster, TradeSide};
use tallyline_workflows::api;
use tallyline_workflows::api::model::{CargoPage, ReadingIssue};

const FIRST_SIZES: &[&str] = &["1", "2", "4", "8", "16"];

struct PyroLines<'a>(&'a [&'a str]);

impl ShopDetector for PyroLines<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe(
            "IN STOCK x",
            [[18., 101.], [93., 101.], [93., 113.], [18., 113.]],
        )?;
        for (y, start, labels) in [
            (239., 250., self.0),
            (385., 287., &["8", "16", "24", "32"]),
            (531., 288., &["8", "16", "24", "32"]),
            (677., 289., &["8", "16", "24", "32"]),
        ] {
            lines.observe(
                "AVAILABLE CARGO SIZE (SCU)",
                [
                    [226., y - 31.],
                    [404., y - 31.],
                    [404., y - 22.],
                    [226., y - 22.],
                ],
            )?;
            let mut x = start;
            for &label in labels {
                let half = if label.len() == 1 { 4. } else { 9. };
                lines.observe(
                    label,
                    [
                        [x - half, y - 6.],
                        [x + half, y - 6.],
                        [x + half, y + 6.],
                        [x - half, y + 6.],
                    ],
                )?;
                x += 35.;
            }
        }
        Ok(())
    }
}

pub(super) fn public_shop() -> Option<tallyline_recognition::api::model::PreparedPanels> {
    let source = include_bytes!("../../../../corpus/public/pyro-gateway-stanton-01/buy-1.jpg");
    let ImageIntake::Decoded(decoded) = files::read_image(source, &ImageIntakeSettings::default())
    else {
        return None;
    };
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[1306., 216.], [1758., 216.], [1758., 984.], [1306., 984.]],
            output: [452, 768],
        },
        location: PanelGeometry {
            corners: [[272., 255.], [676., 255.], [676., 299.], [272., 299.]],
            output: [404, 44],
        },
        header: [[0., 128.], [2000., 128.], [2000., 202.], [0., 202.]],
        provenance: GeometryProvenance::Manual,
    };
    recognition::prepare_panels(&decoded.raster, &supplied, PanelLimits::default()).ok()
}

#[test]
fn the_four_visible_size_sets_match_the_transcribed_cards_on_the_public_buy_page() {
    let panels = public_shop().expect("public panel geometry");
    let cards = [
        (128., 265., "HEPHAESTANITE"),
        (274., 411., "IRON"),
        (419., 557., "ALUMINUM"),
        (566., 704., "ARGON"),
        (713., 851., ""),
    ]
    .map(|(top, bottom, name)| {
        (
            CardGeometry {
                top: CardBorder::Detected([top; 2]),
                bottom: CardBorder::Detected([bottom; 2]),
                name: None,
                price_digits: &[],
            },
            NameEvidence::Complete(name),
        )
    });
    let page = CargoPage::read(
        ScrollPage::new(
            fixture::capture(1),
            CaptureInstant::Certain(fixture::NOW),
            None,
        ),
        &panels,
        ListViewport::new(88., 730., 50).unwrap(),
        NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).expect("field bands"),
        Vec::from(cards),
        LocationEvidence::Complete("PYRO GATEWAY"),
        &mut PyroLines(FIRST_SIZES),
    )
    .unwrap();
    let mut report = fixture::draft().unwrap();
    let iron = report
        .rows()
        .iter()
        .find(|row| row.commodity() == fixture::IRON)
        .unwrap()
        .id();
    let first = report.add_commodity(fixture::HEPHAESTANITE).unwrap();
    let aluminum = report.add_commodity(fixture::ALUMINUM).unwrap();
    let argon = report.add_commodity(fixture::ARGON).unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let proposed = api::review_cargo(&context, &[page]).unwrap();
    for (index, id) in [first, iron, aluminum, argon].into_iter().enumerate() {
        let reading = proposed.row(&context, id).unwrap().reading();
        assert!(reading.findings().is_empty(), "{index} {reading:?}");
        let field = reading.field().unwrap();
        assert_eq!(field.observations()[0].source().card_index(), index);
        let expected = if index == 0 {
            &ContainerSize::ALL[..5]
        } else {
            &ContainerSize::ALL[3..]
        };
        assert_eq!(field.proposal().unwrap(), expected);
        assert!(reading.eligible_sizes().is_none());
    }
}

#[test]
fn discovered_cards_keep_their_size_strip_in_screen_order() {
    let panels = public_shop().unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let rows = api::preview_shop(&panels, &snapshot, &mut PyroLines(FIRST_SIZES)).unwrap();
    assert_eq!(rows.len(), 4);
    for (index, (row, centre)) in rows.iter().zip([239, 385, 531, 677]).enumerate() {
        let expected = if index == 0 {
            &ContainerSize::ALL[..5]
        } else {
            &ContainerSize::ALL[3..]
        };
        assert_eq!(row.sizes.value.as_deref(), Some(expected));
        let [strip] = &row.sizes.regions[..] else {
            panic!("expected one size strip on card {index}");
        };
        let [x, y, width, height] = strip.bounds();
        assert!(x < 246 && x + width > 403);
        assert!(y < centre - 6 && y + height > centre + 6 && height < 60);
        assert_eq!(strip.digit_height(), None);
    }
}

#[test]
fn a_missing_label_or_a_gap_never_borrows_a_size_from_a_neighbour() {
    let panels = public_shop().unwrap();
    let snapshot = fixture::snapshot().unwrap();
    for labels in [&FIRST_SIZES[..4], &["1", "2", "4", "8", "24"]] {
        let rows = api::preview_shop(&panels, &snapshot, &mut PyroLines(labels)).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .all(|row| row.sizes.value.as_deref() == Some(&ContainerSize::ALL[3..]))
        );
    }
}

#[test]
fn the_first_buy_page_only_covers_the_top_third_of_the_scroll_track() {
    let panels = public_shop().unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let mut detector = ShopText { calls: 0 };
    let preview = api::read_shop_preview(&panels, &snapshot, &mut detector).unwrap();
    assert_eq!(detector.calls, 1);
    let thumb = preview.thumb().expect("visible right-hand track");
    let [start, end, track] = thumb.interval();
    assert_eq!(start, 0);
    assert!((628..=636).contains(&track), "{thumb:?}");
    assert!((209..=215).contains(&end), "{thumb:?}");
}

struct ShopText {
    calls: usize,
}

impl ShopDetector for ShopText {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        self.calls += 1;
        assert_eq!([shop.width(), shop.height()], [452, 768]);
        for (y, name, quantity, price, status) in [
            (566., "ARGON", "24,000 SCU", "¤316/SCU", "MAX INVENTORY"),
            (
                419.,
                "ALUMINUM",
                "969 SCU",
                "¤3,128/SCU",
                "VERY HIGH INVENTORY",
            ),
            (274., "IRON", "4 SCU", "¤2,850/SCU", "VERY LOW INVENTORY"),
            (
                128.,
                "HEPHAESTANITE",
                "789 SCU",
                "¤4,167/SCU",
                "VERY HIGH INVENTORY",
            ),
        ] {
            field(lines, price, 330., y + 42.)?;
            field(lines, name, 96., y + 12.)?;
            field(lines, status, 96., y + 44.)?;
            field(lines, quantity, 330., y + 12.)?;
        }
        field(lines, "IN STOCK x", 18., 101.)
    }
}

pub(super) fn field(
    lines: &mut ShopLines<'_>,
    text: &str,
    x: f64,
    y: f64,
) -> Result<(), LayoutRefusal> {
    lines.observe(
        text,
        [[x, y], [x + 80., y], [x + 80., y + 11.], [x, y + 11.]],
    )
}

#[test]
fn preview_discovers_closed_cards_and_joins_their_fields_in_one_pass() {
    let mut detector = ShopText { calls: 0 };
    let snapshot = fixture::snapshot().unwrap();
    let panels = public_shop().expect("public panel geometry");
    let rows = api::preview_shop(&panels, &snapshot, &mut detector).unwrap();
    assert_eq!(detector.calls, 1);
    let expected = [
        (fixture::HEPHAESTANITE, "789", "4167"),
        (fixture::IRON, "4", "2850"),
        (fixture::ALUMINUM, "969", "3128"),
        (fixture::ARGON, "24000", "316"),
    ];
    assert_eq!(rows.len(), expected.len(), "{rows:?}");
    for (row, (commodity, scu, price)) in rows.iter().zip(expected) {
        assert_eq!(row.commodity.value, NameDecision::Unique(commodity));
        assert_eq!(row.quantity.value, Ok(scu.parse().unwrap()));
        assert_eq!(row.price.value, Ok(price.parse().unwrap()));
        assert!(row.sizes.value.is_none());
        assert_eq!(row.sizes.regions.len(), 1);
    }
    let iron = &rows[1];
    let [name] = &iron.commodity.regions[..] else {
        panic!("one name")
    };
    let [price] = &iron.price.regions[..] else {
        panic!("one price")
    };
    let [amount] = &iron.quantity.regions[..] else {
        panic!("one amount")
    };
    assert_eq!(name.bounds(), [96, 286, 80, 11]);
    assert_eq!(price.bounds(), [330, 316, 80, 11]);
    assert_eq!(amount.bounds(), [330, 286, 80, 11]);
}

struct PartialRead<'a> {
    header: &'a str,
    x: f64,
    outcome: Result<(), LayoutRefusal>,
}

impl ShopDetector for PartialRead<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, self.header, self.x, 101.)?;
        field(lines, "IRON", 96., 286.)?;
        field(lines, "4ISCU", 330., 286.)?;
        field(lines, "¤2,850/SCU", 330., 316.)?;
        field(lines, "unreadable/SCU", 332., 316.)?;
        field(lines, "ALUMINUM", 96., 431.)?;
        field(lines, "ARGON", 96., 431.)?;
        field(lines, "8,150/SCU", 330., 461.)?;
        field(lines, "0 SCU", 330., 431.)?;
        self.outcome
    }
}

#[test]
fn each_preview_row_carries_the_side_resolved_from_the_shop_heading() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().expect("mapped catalogue");
    for (header, expected) in [("IN STOCK", TradeSide::Buy), ("IN DEMAND", TradeSide::Sell)] {
        let mut detector = PartialRead {
            header,
            x: 18.,
            outcome: Ok(()),
        };
        let rows = api::preview_shop(&panels, &snapshot, &mut detector).expect("shop preview");
        assert_eq!(rows.len(), 2, "{header}");
        for row in rows {
            assert_eq!(row.side, Some(expected), "{header}");
        }
    }
}

#[test]
fn competing_readings_and_uncertain_digits_do_not_supply_suggestions() {
    let mut detector = PartialRead {
        header: "IN STOCK",
        x: 18.,
        outcome: Ok(()),
    };
    let snapshot = fixture::snapshot().unwrap();
    let panels = public_shop().expect("public panel geometry");
    let rows = api::preview_shop(&panels, &snapshot, &mut detector).unwrap();
    let [iron, unknown] = rows.as_slice() else {
        panic!("expected exactly two observations, got {rows:?}");
    };
    assert_eq!(iron.commodity.value, NameDecision::Unique(fixture::IRON));
    assert_eq!(iron.price.value, Err(ReadingIssue::Multiple));
    let [first, second] = iron.price.regions.as_slice() else {
        panic!("two competing prices");
    };
    assert_eq!(first.bounds(), [330, 316, 80, 11]);
    assert_eq!(second.bounds(), [332, 316, 80, 11]);
    assert_eq!(iron.quantity.value.ok(), None);
    assert_eq!(unknown.commodity.value, NameDecision::Unmatched);
    assert_eq!(unknown.price.value.ok(), None);
    assert_eq!(unknown.quantity.value.ok(), Some("0".parse().unwrap()));
}

#[test]
fn status_text_closed_sections_and_interrupted_reads_cannot_supply_rows() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    for (header, x) in [
        ("OUT OF STOCK", 96.),
        ("IN STOCK +", 18.),
        ("NO DEMAND", 18.),
    ] {
        let mut detector = PartialRead {
            header,
            x,
            outcome: Ok(()),
        };
        let rows = api::preview_shop(&panels, &snapshot, &mut detector).unwrap();
        assert!(rows.is_empty(), "{header}: {rows:?}");
    }
    let mut interrupted = PartialRead {
        header: "IN STOCK",
        x: 18.,
        outcome: Err(LayoutRefusal::Detector),
    };
    assert!(api::preview_shop(&panels, &snapshot, &mut interrupted).is_none());
}

struct Unresolved;

impl ShopDetector for Unresolved {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, "IN STOCK", 18., 101.)?;
        field(lines, "OPAQUE", 96., 286.)?;
        field(lines, "4ISCU", 330., 286.)?;
        field(lines, "¤2,850/SCU", 330., 316.)?;
        field(lines, "unreadable/SCU", 332., 316.)
    }
}

#[test]
fn a_card_without_a_single_suggestion_keeps_its_inspectable_fields() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    let rows = api::preview_shop(&panels, &snapshot, &mut Unresolved).unwrap();
    let [row] = rows.as_slice() else {
        panic!("one card with inspectable sources, got {rows:?}");
    };
    assert_eq!(row.commodity.value, NameDecision::Unmatched);
    assert_eq!(row.commodity.regions.len(), 1);
    assert!(row.quantity.value.is_err());
    assert_eq!(row.quantity.regions.len(), 1);
    assert_eq!(row.price.value, Err(ReadingIssue::Multiple));
    assert_eq!(row.price.regions.len(), 2);
}

struct ConflictingSide;

impl ShopDetector for ConflictingSide {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        PartialRead {
            header: "IN DEMAND",
            x: 18.,
            outcome: Ok(()),
        }
        .read_shop(shop, lines)?;
        for y in [145., 291., 436., 583.] {
            field(lines, "SHOP QUANTITY", 280., y)?;
        }
        Ok(())
    }
}

#[test]
fn opposing_shop_witnesses_refuse_the_whole_preview() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    assert!(api::preview_shop(&panels, &snapshot, &mut ConflictingSide).is_none());
}

struct OverlappingName;

impl ShopDetector for OverlappingName {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, "IN STOCK", 18., 101.)?;
        field(lines, "IRON", 96., 286.)?;
        lines.observe(
            "ORE",
            [[96., 286.], [176., 286.], [176., 442.], [96., 442.]],
        )?;
        field(lines, "ALUMINUM", 96., 431.)?;
        for y in [286., 431.] {
            field(lines, "4 SCU", 330., y)?;
        }
        Ok(())
    }
}

#[test]
fn a_box_spanning_cards_blocks_both_names_without_becoming_a_field_source() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    let rows = api::preview_shop(&panels, &snapshot, &mut OverlappingName).unwrap();
    assert_eq!(rows.len(), 2);
    for (row, y) in rows.iter().zip([286, 431]) {
        assert_eq!(row.commodity.value, NameDecision::Unmatched);
        let [name] = row.commodity.regions.as_slice() else {
            panic!("only the name within this card is a source");
        };
        assert_eq!(name.bounds(), [96, y, 80, 11]);
        assert_eq!(row.quantity.value, Ok("4".parse().unwrap()));
    }
}

#[test]
fn unmatched_and_overlong_names_can_be_excluded_from_the_preview() {
    use tallyline_workflows::api::model::ShopChoice::Excluded;

    let panels = public_shop().unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let missing = api::read_shop_preview(&panels, &snapshot, &mut OverlappingName).unwrap();
    let excessive = api::read_shop_preview(&panels, &snapshot, &mut NameLimits).unwrap();
    assert!(missing.select_names(&[Excluded; 2]).is_some());
    assert!(excessive.select_names(&[Excluded; 4]).is_some());
}

struct NameLimits;

impl ShopDetector for NameLimits {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, "IN STOCK", 18., 101.)?;
        field(lines, "IRON\n(ORE)", 96., 140.)?;
        for (text, y) in [("IRON", 286.), ("(ORE)", 301.), ("OTHER", 316.)] {
            field(lines, text, 96., y)?;
        }
        let padded = format!("{:<4091}", "IRON");
        field(lines, &padded, 96., 431.)?;
        field(lines, "(ORE)", 96., 446.)?;
        field(lines, &padded[..4090], 96., 578.)?;
        field(lines, "(ORE)", 96., 593.)?;
        for y in [140., 286., 431., 578.] {
            field(lines, "4 SCU", 330., y)?;
        }
        Ok(())
    }
}

#[test]
fn the_complete_name_budget_counts_original_bytes_and_lines_without_losing_other_fields() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    let rows = api::preview_shop(&panels, &snapshot, &mut NameLimits).unwrap();
    let [single, three, too_long, exact] = rows.as_slice() else {
        panic!("four cards")
    };
    for row in [single, exact] {
        assert!(
            matches!(&row.commodity.value, NameDecision::Ambiguous(ids) if ids.contains(&CommodityId(26)))
        );
    }
    for (row, boxes) in [(three, 3), (too_long, 2)] {
        assert_eq!(row.commodity.value, NameDecision::LimitExceeded);
        assert_eq!(row.commodity.regions.len(), boxes);
    }
    for row in rows {
        assert_eq!(row.quantity.value, Ok("4".parse().unwrap()));
    }
}

#[test]
fn the_preview_checks_the_combined_candidate_count_before_returning_any_rows() {
    use tallyline_reference_data::api::model::{
        CachedReference, Commodity, CommodityAverages, EndpointData, UexEnvironment,
    };
    use tallyline_shared_kernel::api::model::Timestamp;

    let panels = public_shop().expect("public panel geometry");
    let preview = |count| {
        let goods = (1..=count)
            .map(|id| {
                Commodity::new(
                    CommodityId(id),
                    "Iron Ore",
                    &format!("ORE{id}"),
                    true,
                    CommodityAverages::default(),
                )
            })
            .collect();
        let data = CachedReference::new(
            Timestamp::from_seconds(950),
            EndpointData::Commodities(goods),
        );
        let snapshot = super::support::snapshot_records(vec![data], UexEnvironment::Live).unwrap();
        api::preview_shop(&panels, &snapshot, &mut WrappedNames)
    };
    let rows = preview(8192).unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert!(matches!(row.commodity.value, NameDecision::Ambiguous(ids) if ids.len() == 8192));
    }
    assert!(preview(8193).is_none());
}

pub(super) struct WrappedNames;

impl ShopDetector for WrappedNames {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, "IN STOCK", 18., 101.)?;
        for (y, offset) in [(274., 29.), (419., 40.)] {
            field(lines, "ORE", 96., y + offset)?;
            field(lines, "IRON", 96., y + 12.)?;
            field(lines, "4 SCU", 330., y + 12.)?;
        }
        field(lines, "2,850/SCU", 330., 316.)?;
        field(lines, "2,950/SCU", 332., 316.)?;
        Ok(())
    }
}

#[test]
fn a_second_line_crossing_or_below_the_quantity_band_blocks_the_shorter_name() {
    let panels = public_shop().expect("public panel geometry");
    let snapshot = fixture::snapshot().unwrap();
    let rows = api::preview_shop(&panels, &snapshot, &mut WrappedNames).unwrap();
    assert_eq!(rows.len(), 2);
    for (row, top) in rows.iter().zip([286, 431]) {
        assert_eq!(
            row.commodity.value,
            NameDecision::Ambiguous(vec![fixture::IRON, CommodityId(26)])
        );
        let [first, second] = &row.commodity.regions[..] else {
            panic!("both lines must be inspectable")
        };
        assert_eq!(first.bounds()[1], top);
        assert!(second.bounds()[1] > top);
        assert_eq!(row.quantity.value.ok(), Some("4".parse().unwrap()));
    }
}
