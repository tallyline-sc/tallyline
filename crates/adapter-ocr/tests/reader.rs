// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public lazy Small reader contracts without native initialisation.

#![expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
use std::path::Path;
use std::time::Duration;
use tallyline_adapter_ocr::api::model::{
    OcrRuntimeSettings, SmallOcrAssets, SmallOcrReader, SmallSessionState,
};
use tallyline_recognition::api;
use tallyline_shared_kernel::api::model::ImageRaster;

#[test]
fn r_ocr_1__new_reader_and_idle_cleanup_do_not_create_native_sessions() {
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    let mut reader = SmallOcrReader::new(
        &assets,
        OcrRuntimeSettings::default(),
        || Duration::from_secs(300),
        || Err(tallyline_adapter_ocr::api::model::RuntimeLoadError::Location),
    );
    assert_eq!(reader.session_state(), SmallSessionState::Empty);
    assert!(!reader.close_if_idle().unwrap());
    assert_eq!(reader.session_state(), SmallSessionState::Empty);
}

#[test]
fn r_ocr_1__raw_line_input_is_bounded_before_any_native_session_is_requested() {
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    let mut reader = SmallOcrReader::new(
        &assets,
        OcrRuntimeSettings::default(),
        || Duration::ZERO,
        || Err(tallyline_adapter_ocr::api::model::RuntimeLoadError::Location),
    );
    let image = ImageRaster::new(3201, 48, vec![0; 3201 * 48]).unwrap();
    assert!(matches!(
        reader.read_line(&image),
        Err(tallyline_adapter_ocr::api::model::SmallReaderError::Input(
            _
        ))
    ));
    assert_eq!(reader.session_state(), SmallSessionState::Empty);
}

#[test]
fn r_ocr_1__failed_runtime_initialisation_is_not_retried_on_a_later_line() {
    use tallyline_adapter_ocr::api::model::{RuntimeLoadError, SmallReaderError};
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    let mut reader = SmallOcrReader::new(
        &assets,
        OcrRuntimeSettings::default(),
        || Duration::ZERO,
        || Err(RuntimeLoadError::Location),
    );
    let image = ImageRaster::new(1, 1, vec![0xff00_0000]).unwrap();
    assert!(matches!(
        reader.read_line(&image),
        Err(SmallReaderError::Runtime(RuntimeLoadError::Location))
    ));
    assert!(matches!(
        reader.read_line(&image),
        Err(SmallReaderError::RuntimeInitialiserConsumed)
    ));
}

#[test]
fn r_ocr_1__raw_image_input_is_bounded_before_requesting_the_app_runtime() {
    use tallyline_adapter_ocr::api::model::{RuntimeLoadError, SmallReaderError};
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    let mut reader = SmallOcrReader::new(
        &assets,
        OcrRuntimeSettings::default(),
        || Duration::ZERO,
        || Err(RuntimeLoadError::Location),
    );
    let image = ImageRaster::new(3000, 736, vec![0; 3000 * 736]).unwrap();
    assert!(matches!(
        reader.read_image(&image),
        Err(SmallReaderError::Input(_))
    ));
    assert_eq!(reader.session_state(), SmallSessionState::Empty);
}

#[test]
fn r_ocr_1__raw_reader_identifies_its_portable_geometry_and_crop_profile() {
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    let reader = SmallOcrReader::new(
        &assets,
        OcrRuntimeSettings::default(),
        || Duration::ZERO,
        || Err(tallyline_adapter_ocr::api::model::RuntimeLoadError::Location),
    );
    assert_eq!(
        reader.profile().identifier(),
        "ppocr-small-portable-db-bilinear-v1"
    );
}

#[test]
fn r_ocr_17__anchor_port_reports_the_initialiser_refusal_without_publishing_a_partial_scan() {
    use tallyline_recognition::api::model::{AnchorReadError, AnchorSettings};

    let source = ImageRaster::new(736, 736, vec![0; 736 * 736]).unwrap();
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    assert_initialiser_refusal(&assets, |reader| {
        assert_eq!(
            api::find_text_anchors(&source, AnchorSettings::default(), reader),
            Err(AnchorReadError::Detector)
        );
    });
}

#[test]
fn r_ocr_4__shop_port_reports_the_initialiser_refusal_without_publishing_a_side() {
    use tallyline_recognition::api::model::{
        GeometryProvenance, LayoutRefusal, ListViewport, PanelGeometry, PanelLimits, SuppliedPanels,
    };

    let source = ImageRaster::new(128, 128, vec![0xff20_2020; 128 * 128]).expect("test raster");
    let supplied = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[48., 16.], [112., 16.], [112., 112.], [48., 112.]],
            output: [64, 96],
        },
        location: PanelGeometry {
            corners: [[8., 16.], [40., 16.], [40., 32.], [8., 32.]],
            output: [32, 16],
        },
        header: [[0., 0.], [128., 0.], [128., 8.], [0., 8.]],
        provenance: GeometryProvenance::Manual,
    };
    let panels = api::prepare_panels(&source, &supplied, PanelLimits::default())
        .expect("separate shop and location panels below the header");
    let viewport = ListViewport::new(16., 92., 50).expect("shop list below the tabs");
    let layout = api::assess_layout(&panels, viewport, &[]).expect("empty shop list");
    let assets =
        SmallOcrAssets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/small")).unwrap();
    assert_initialiser_refusal(&assets, |reader| {
        assert!(matches!(
            layout.read_shop(&panels, reader),
            Err(LayoutRefusal::Detector)
        ));
    });
}

#[test]
fn r_ocr_5__probe_projects_the_first_emission_onto_the_same_rectified_price_line() {
    use tallyline_adapter_ocr::api::model::{CtcDecoder, DetectionBox, SmallTextLine};

    let mut image = vec![0xff20_2020; 160 * 32];
    let mask = [
        "##.............##",
        "###...........###",
        ".###############.",
        "..#############..",
        "..###.......###..",
        ".###.........###.",
        ".##...........##.",
        "###...........###",
        "###...........###",
        "###...........###",
        ".##...........##.",
        ".###.........###.",
        "..###.......###..",
        "..#############..",
        ".###############.",
        "###...........###",
        "##.............##",
    ];
    for (row, ink) in mask.iter().enumerate() {
        for (x, byte) in ink.bytes().enumerate() {
            if byte == b'#' {
                image[(row + 6) * 160 + 6 + x] = 0xffdd_cc88;
            }
        }
        image[(row + 6) * 160 + 32..(row + 6) * 160 + 40].fill(0xffdd_cc88);
    }
    let source = ImageRaster::new(160, 32, image).expect("native crop");
    let decoder = CtcDecoder::new(vec!["8".to_owned(), "235/SCU".to_owned()]).expect("labels");
    let mut frames = [[1., 0., 0.]; 40];
    frames[3] = [0., 1., 0.];
    frames[8] = [0., 0., 1.];
    let line = SmallTextLine {
        region: DetectionBox {
            corners: [[0., 0.], [160., 0.], [160., 32.], [0., 32.]],
            probability: 1.,
        },
        reading: decoder
            .decode(frames.as_flattened(), [1, 40, 3])
            .expect("CTC reading"),
    };
    let geometry = line
        .price_geometry(&source)
        .expect("valid region")
        .expect("visible glyph");
    assert_eq!(geometry.first_character, 16..22);
    assert_eq!(geometry.currency, 6..23);
}

fn assert_initialiser_refusal(
    assets: &SmallOcrAssets,
    check: impl FnOnce(&mut SmallOcrReader<'_>),
) {
    use std::cell::Cell;
    use tallyline_adapter_ocr::api::model::RuntimeLoadError;
    let attempts = Cell::new(0);
    let mut reader = SmallOcrReader::new(
        assets,
        OcrRuntimeSettings::default(),
        || Duration::ZERO,
        || {
            attempts.set(attempts.get() + 1);
            Err(RuntimeLoadError::Location)
        },
    );
    check(&mut reader);
    assert_eq!(attempts.get(), 1);
    assert_eq!(reader.session_state(), SmallSessionState::Empty);
    assert!(!reader.has_retained_input());
}
