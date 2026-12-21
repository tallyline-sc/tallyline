// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pyro Gateway panel proposals from supplied titles on the decoded public JPEG.

use tallyline_adapter_files::api as files;
use tallyline_adapter_files::api::model::{ImageIntake, ImageIntakeSettings};
use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, CardBorder, CardGeometry, CargoBoxes,
    EstimatedPanels, GeometryProvenance, LayoutRefusal, ListViewport, PanelLimits, PreparedPanels,
    ShopProfile, TerminalProfile,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

#[derive(Default)]
struct PyroTitles {
    calls: usize,
}

impl TextDetector for PyroTitles {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.calls += 1;
        if tile.height() != 1125 {
            return Ok(());
        }
        lines.observe(
            "SHOP INVENTORY",
            [[1320., 216.], [1460., 216.], [1460., 236.], [1320., 236.]],
            None,
        )?;
        lines.observe(
            "YOUR INVENTORIES",
            [[272., 230.], [434., 230.], [434., 250.], [272., 250.]],
            None,
        )
    }
}

fn check_layout_selection(
    raster: &ImageRaster,
    profile: TerminalProfile,
    masked: &PreparedPanels<Option<EstimatedPanels>>,
) -> Result<(), &'static str> {
    let off_screen = TerminalProfile {
        shop: ShopProfile::new([14., 10.], 140., [900., 778.], 0.1).ok_or("invalid wide shop")?,
        ..profile
    };
    for layouts in [[profile, off_screen], [off_screen, profile]] {
        let mut titles = PyroTitles::default();
        let selection =
            api::match_terminal_profiles(raster, AnchorSettings::default(), &mut titles, &layouts)
                .map_err(|_| "coarse or native search failed")?;
        assert_eq!(titles.calls, 2);
        assert!(selection.measured().is_none());
        let candidate = selection.for_review().ok_or("missing unique preview")?;
        assert_eq!(candidate.profile(), profile);
        let prepared = candidate
            .prepare_preview([452, 768], [404, 44], PanelLimits::default())
            .map_err(|_| "could not prepare masked preview")?;
        assert_eq!(prepared.provenance(), masked.provenance());
        assert!(prepared.requires_privacy_confirmation());
        assert_eq!(prepared.shop(), masked.shop());
        assert_eq!(prepared.location(), masked.location());
    }
    Ok(())
}

#[test]
fn the_buy_fixture_needs_an_explicit_profile_preview_below_the_header() {
    let source = include_bytes!("../../../corpus/public/pyro-gateway-stanton-01/buy-1.jpg");
    let ImageIntake::Decoded(decoded) = files::read_image(source, &ImageIntakeSettings::default())
    else {
        panic!("the public JPEG must decode");
    };
    let profile = TerminalProfile::pyro_gateway_preview().unwrap();
    let search = api::find_terminal_frames(
        &decoded.raster,
        AnchorSettings::default(),
        &mut PyroTitles::default(),
        profile,
    )
    .unwrap();
    assert!(search.shop().is_none());
    let preview = search
        .profile_preview()
        .expect("titles provide a layout candidate");
    assert_eq!(preview.shop()[0], [1306., 216.]);
    let masked = search
        .prepare_preview([452, 768], [404, 44], PanelLimits::default())
        .expect("consistent title positions admit a masked preview");
    assert_eq!(masked.provenance(), Some(preview.estimated()));
    check_layout_selection(&decoded.raster, profile, &masked).expect("match the reviewed layout");
    assert!(masked.requires_privacy_confirmation());
    let shop = masked.shop().raster().argb();
    assert!(shop[..452 * 12].iter().all(|pixel| *pixel == 0xff00_0000));
    assert!(
        shop[452 * 40..452 * 60]
            .iter()
            .any(|pixel| *pixel != 0xff00_0000)
    );
    let header = [[0., 128.], [2000., 128.], [2000., 202.], [0., 202.]];
    let panels = preview
        .prepare(header, [452, 768], [404, 44], PanelLimits::default())
        .unwrap();
    assert_eq!(panels.provenance(), GeometryProvenance::Profile);
    check_cargo_boxes(&panels).expect("cargo outlines on complete Pyro Gateway cards");
    assert_eq!(panels.location(), masked.location());
    assert_eq!(panels.shop().transform(), masked.shop().transform());
    assert!(panels.requires_privacy_confirmation());
    assert_eq!(
        panels.shop().transform().to_source([0., 0.]),
        Some([1306., 216.])
    );
    assert_eq!(
        panels.location().transform().to_source([0., 0.]),
        Some([272., 255.])
    );
    assert!(
        preview
            .prepare([[0.; 2]; 4], [452, 768], [404, 44], PanelLimits::default())
            .is_err()
    );
}

fn check_cargo_boxes(panels: &PreparedPanels) -> Result<(), LayoutRefusal> {
    let viewport = ListViewport::new(88., 730., 50)?;
    let cards = [
        (128., 265.),
        (274., 411.),
        (419., 557.),
        (566., 704.),
        (713., 851.),
    ]
    .map(|(top, bottom)| CardGeometry {
        top: CardBorder::Detected([top; 2]),
        bottom: CardBorder::Detected([bottom; 2]),
        name: None,
        price_digits: &[],
    });
    let layout = api::assess_layout(panels, viewport, &cards)?;
    assert_eq!(
        layout.cargo_boxes(panels)?,
        [
            (0, CargoBoxes::Count(5)),
            (1, CargoBoxes::Count(4)),
            (2, CargoBoxes::Count(4)),
            (3, CargoBoxes::Count(4)),
        ]
    );
    Ok(())
}
