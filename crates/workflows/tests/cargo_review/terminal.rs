// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic shop lines, card borders and an in-memory terminal catalogue.

use tallyline_game::api::model::{CaptureInstant, EnvironmentMapping, GameEnvironment};
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, DecimalPrices, GeometryProvenance, LayoutRefusal, ListViewport,
    LocationEvidence, NameEvidence, NumericProfile, PanelGeometry, PanelLimits, ScrollPage,
    ScrollThumb, SendThreshold, ShopLines, SuppliedPanels,
};
use tallyline_recognition::api::{self, ShopDetector};
use tallyline_reference_data::api::model::{
    CachedReference, Commodity, CommodityAverages, EndpointData, NameSettings, PricePrior,
    PriorProvenance, PriorValues, ReferenceSnapshot, Terminal, TerminalPriors, TerminalText,
    UexEnvironment,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_reporting::api::model::{
    GroupingError, InvalidReport, Report, ReportGroup, ReportId, ReportKey, ReportMembership,
    ReportState, ScanForGrouping, StockSettings,
};
use tallyline_reporting::api::{ManualReviewer, ReportGrouper};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{
    CaptureId, CommodityId, ImageRaster, TerminalId, Timestamp, TradeSide,
};
use tallyline_workflows::api::model::{CargoContext, CargoPage};

pub(crate) const NOW: Timestamp = Timestamp::from_seconds(1_000);
const TERMINAL: TerminalId = TerminalId(11);
const GOLD: CommodityId = CommodityId(42);
pub(crate) const IRON: CommodityId = CommodityId(25);

pub(crate) fn capture(seed: u8) -> CaptureId {
    CaptureId::from_sha256([seed; 32])
}

pub(crate) fn draft() -> Result<Report, InvalidReport> {
    let key = ReportKey::new(TERMINAL, TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = Report::manual(ReportId(7), key, NOW, None)?;
    report.add_commodity(GOLD)?;
    report.add_commodity(IRON)?;
    Ok(report)
}

pub(crate) fn group(seeds: &[u8]) -> Result<ReportGroup, GroupingError> {
    let scans = seeds
        .iter()
        .map(|&seed| {
            ScanForGrouping::new(
                capture(seed),
                Some(TERMINAL),
                Some(TradeSide::Buy),
                GameEnvironment::Live,
                CaptureInstant::Certain(NOW),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut groups = ReportGrouper::default().group(scans)?;
    if groups.len() != 1 {
        return Err(GroupingError::InvalidSelection);
    }
    groups.pop().ok_or(GroupingError::InvalidSelection)
}

pub(crate) const HEPHAESTANITE: CommodityId = CommodityId(27);
pub(crate) const ALUMINUM: CommodityId = CommodityId(28);
pub(crate) const ARGON: CommodityId = CommodityId(29);

struct Catalogue(Option<TerminalPriors>);
impl Clock for Catalogue {
    fn now(&self) -> Timestamp {
        NOW
    }
}
impl ReferenceDataCache for Catalogue {
    type Error = ();
    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        let terminal = Terminal::new(
            TERMINAL,
            TerminalText {
                name: "Depot".to_owned(),
                nickname: "DP".to_owned(),
                display_name: "Shop".to_owned(),
                location: "Pyro".to_owned(),
            },
            true,
        );
        let goods = [
            (GOLD, "Gold", "GOLD"),
            (IRON, "Iron", "IRON"),
            (CommodityId(26), "Iron (Ore)", "IRNO"),
            (HEPHAESTANITE, "Hephaestanite", "HEPH"),
            (ALUMINUM, "Aluminum", "ALUM"),
            (ARGON, "Argon", "ARGN"),
            (CommodityId(104), "Hydrogen Fuel", "HYDF"),
            (CommodityId(41), "Hydrogen", "HYD"),
            (CommodityId(66), "Revenant Tree Pollen", "POLL"),
            (CommodityId(4), "Altruciatoxin", "ALTR"),
        ]
        .map(|(id, name, code)| {
            Commodity::new(id, name, code, true, CommodityAverages::new(None, None))
        });
        let mut records = vec![
            CachedReference::new(NOW, EndpointData::Terminals(vec![terminal])),
            CachedReference::new(NOW, EndpointData::Commodities(Vec::from(goods))),
        ];
        if let Some(priors) = self.0.take() {
            records.push(CachedReference::new(
                NOW,
                EndpointData::TerminalPriors(priors),
            ));
        }
        Ok(records)
    }
    fn replace(&mut self, _: &CachedReference) -> Result<(), Self::Error> {
        Err(())
    }
}

pub(crate) fn snapshot_with(priors: Option<TerminalPriors>) -> Result<ReferenceSnapshot, String> {
    ReferenceApplication::load(Catalogue(priors), Catalogue(None))
        .map(|catalogue| catalogue.snapshot(UexEnvironment::Live))
        .map_err(|error| format!("{error:?}"))
}

pub(crate) fn context<'a>(
    draft: &'a Report,
    group: &'a ReportGroup,
    snapshot: &'a ReferenceSnapshot,
) -> Result<CargoContext<'a>, GroupingError> {
    Ok(CargoContext {
        draft,
        membership: ReportMembership::new(draft.id(), ReportState::Draft, group)?,
        reviewer: ManualReviewer::new(
            EnvironmentMapping::default(),
            StockSettings::default(),
            None,
        ),
        snapshot,
        now: NOW,
        threshold: SendThreshold::default(),
        names: NameSettings::default(),
        localised: None,
    })
}

pub(crate) fn card(top: f64) -> CardGeometry<'static> {
    CardGeometry {
        top: CardBorder::Detected([top; 2]),
        bottom: CardBorder::Detected([top + 60.; 2]),
        name: Some(top + 6. ..top + 15.),
        price_digits: &[],
    }
}

struct Lines<'a>(&'a [(&'a str, f64, f64)], &'a str);
impl ShopDetector for Lines<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe(self.1, [[8., 17.], [90., 17.], [90., 23.], [8., 23.]])?;
        for &(text, x, y) in self.0 {
            lines.observe(text, [[x, y], [x + 6., y], [x + 6., y + 6.], [x, y + 6.]])?;
        }
        Ok(())
    }
}

pub(crate) fn blank(_: u32, y: u32) -> u32 {
    if (18..=22).contains(&y) {
        0xff00_0000
    } else {
        0xffdd_dddd
    }
}

pub(crate) fn pixel(x: u32, y: u32) -> u32 {
    let outline = |left, top| {
        (left..=left + 10).contains(&x)
            && (top..=top + 13).contains(&y)
            && (x == left || x == left + 10 || y == top || y == top + 13)
    };
    if outline(121, 72) || outline(134, 72) || outline(134, 137) {
        0xff00_0000
    } else {
        blank(x, y)
    }
}

pub(crate) fn page<'name>(
    page: ScrollPage,
    cards: Vec<(CardGeometry<'_>, NameEvidence<'name>)>,
    text: &[(&str, f64, f64)],
    selector: LocationEvidence<'name>,
    draw: fn(u32, u32) -> u32,
    heading: &str,
) -> Result<CargoPage<'name>, LayoutRefusal> {
    let pixels = (0..200)
        .flat_map(|y| (0..160).map(move |x| draw(x, y)))
        .collect();
    let image = ImageRaster::new(160, 200, pixels).map_err(|_| LayoutRefusal::Viewport)?;
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[0., 0.], [160., 0.], [160., 200.], [0., 200.]],
            output: [160, 200],
        },
        location: PanelGeometry {
            corners: [[2., 140.], [30., 140.], [30., 164.], [2., 164.]],
            output: [28, 24],
        },
        header: [[0., 0.], [160., 0.], [160., 8.], [0., 8.]],
        provenance: GeometryProvenance::Manual,
    };
    let panels = api::prepare_panels(&image, &supplied, PanelLimits::default())
        .map_err(|_| LayoutRefusal::Viewport)?;
    CargoPage::read(
        page,
        &panels,
        ListViewport::new(10., 190., 50)?,
        NumericProfile::new(0.6, 0.3, 0.6, DecimalPrices::WholeOnly).ok_or(LayoutRefusal::Field)?,
        cards,
        selector,
        &mut Lines(text, heading),
    )
}

pub(crate) fn prices() -> Result<ReferenceSnapshot, Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for (id, side) in [
        (GOLD, TradeSide::Buy),
        (IRON, TradeSide::Sell),
        (ALUMINUM, TradeSide::Buy),
        (ARGON, TradeSide::Buy),
        (HEPHAESTANITE, TradeSide::Buy),
    ] {
        rows.push(PricePrior::new(
            id,
            side,
            PriorValues {
                price: "123.45".parse()?,
                stock: "0".parse()?,
                status: None,
                container_sizes: vec![],
            },
            PriorProvenance {
                game_version: "4.10.2".to_owned(),
                modified_at: NOW,
            },
        )?);
    }
    Ok(snapshot_with(Some(TerminalPriors::new(TERMINAL, rows)?))?)
}

pub(crate) fn observed(
    seed: u8,
    top: u32,
    bottom: u32,
    heading: &str,
    name: &'static str,
) -> Result<CargoPage<'static>, LayoutRefusal> {
    let scroll = ScrollPage::new(
        capture(seed),
        CaptureInstant::Certain(NOW),
        ScrollThumb::new(top, bottom, 100),
    );
    let mut cards = vec![(card(30.), NameEvidence::Complete(name))];
    if bottom == 100 {
        cards.push((card(160.), NameEvidence::Complete("Argon")));
    }
    let lines: &[(&str, f64, f64)] = if bottom == 100 {
        &[
            ("0 SCU", 121., 36.),
            ("¤250/SCU", 121., 53.),
            ("?/SCU", 130., 52.),
        ]
    } else {
        &[("657 SCU", 121., 36.), ("¤4,800/SCU", 121., 53.)]
    };
    page(
        scroll,
        cards,
        lines,
        LocationEvidence::Complete("Depot"),
        pixel,
        heading,
    )
}
