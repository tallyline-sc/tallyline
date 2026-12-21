// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! File digests and panel dimensions must agree on both roles.

use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_reporting::api::model::ImageHash;
use tallyline_shared_kernel::api::model::CaptureId;
use tallyline_workflows::api::PanelCopyStore;
use tallyline_workflows::api::model::{ManualPanels, PanelCopyFailure, SourceGeometry};

fn encoded(geometry: &SourceGeometry, capture: CaptureId, sizes: [u32; 4]) -> Vec<u8> {
    let mut hash = Sha256::new();
    for word in geometry
        .dimensions()
        .into_iter()
        .chain(geometry.shop().into_iter().flatten())
        .chain(geometry.location().into_iter().flatten())
        .chain([geometry.header_bottom()])
    {
        hash.update(word.to_be_bytes());
    }
    let mut bytes = b"TLPNL001".to_vec();
    bytes.extend_from_slice(capture.as_sha256());
    bytes.extend_from_slice(&hash.finalize());
    for word in sizes {
        bytes.extend_from_slice(&word.to_be_bytes());
    }
    let [width, height] = geometry.shop_dimensions();
    let [other_width, other_height] = geometry.location_dimensions();
    let pixels = width * height + other_width * other_height;
    bytes.resize(bytes.len() + pixels as usize * size_of::<u32>(), 0);
    bytes
}

#[test]
fn a_rehashed_pair_cannot_transpose_either_raster_while_preserving_the_pixel_count() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-panel-roles-{}", std::process::id()));
    let pairs = PanelCopies::new(root.clone(), 1, |_| Some(1)).unwrap();
    let capture = CaptureId::from_sha256([3; 32]);
    let geometry = ManualPanels::new(
        [[6, 2], [11, 2], [11, 9], [6, 9]],
        [[0, 2], [3, 2], [3, 6], [0, 6]],
        1,
    )
    .source_geometry([12, 10])
    .unwrap();
    let load = |sizes| {
        let bytes = encoded(&geometry, capture, sizes);
        let digest = Sha256::digest(&bytes);
        use std::fmt::Write;
        let mut name = String::new();
        for byte in &digest {
            write!(&mut name, "{byte:02x}").unwrap();
        }
        let file = root.join(format!("{name}.pair"));
        fs::write(&file, bytes).unwrap();
        let result = pairs.load_pair(capture, ImageHash::new(digest.into()), &geometry);
        fs::remove_file(file).unwrap();
        result
    };
    let valid = load([5, 7, 3, 4]);
    let swapped_shop = load([7, 5, 3, 4]);
    let swapped_location = load([5, 7, 4, 3]);
    fs::remove_dir(root).unwrap();
    assert!(valid.is_ok());
    assert_eq!(swapped_shop, Err(PanelCopyFailure::MissingOrChanged));
    assert_eq!(swapped_location, Err(PanelCopyFailure::MissingOrChanged));
}
