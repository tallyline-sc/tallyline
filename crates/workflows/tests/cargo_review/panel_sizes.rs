// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Logical file sizes for distinct source-scale panel dimensions.

use super::{fixture, queue, select};
use std::sync::Arc;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_recognition::api::ShopDetector;
use tallyline_recognition::api::model::{LayoutRefusal, ShopLines};
use tallyline_reporting::api::model::GroupingWindow;
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_workflows::api::model::{ManualPanels, SelectedShop, ShopPreview};

struct Card;

impl ShopDetector for Card {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        let w = f64::from(shop.width());
        let y = f64::from(shop.height()) * 0.25;
        for (text, left, top) in [
            ("IN STOCK x", 0.04, y - 0.09 * w),
            ("IRON", 0.20, y + 0.02 * w),
            ("0 SCU", 0.81, y + 0.02 * w),
            ("¤2,800/SCU", 0.77, y + 0.10 * w),
        ] {
            let x = left * w;
            let right = x + w * 0.15;
            let bottom = top + w * 0.025;
            lines.observe(text, [[x, top], [right, top], [right, bottom], [x, bottom]])?;
        }
        Ok(())
    }
}

fn outlines([w, h]: [u32; 2], [lw, lh]: [u32; 2]) -> Result<(ImageRaster, ManualPanels), String> {
    let x = lw + 10;
    let width = x + w;
    let height = h + 10;
    let mut pixels = vec![0xff12_3456; (width * height) as usize];
    let top = 10 + h / 4;
    for y in [top, top + w * 3 / 10] {
        for row in y..y + w.div_ceil(190) {
            pixels
                .get_mut((row * width + x) as usize..((row + 1) * width) as usize)
                .ok_or("row outside raster")?
                .fill(0xffcc_cccc);
        }
    }
    let raster = ImageRaster::new(width, height, pixels).map_err(|_| "invalid raster")?;
    let panels = ManualPanels::new(
        [[x, 10], [width, 10], [width, height], [x, height]],
        [[0, 10], [lw, 10], [lw, 10 + lh], [0, 10 + lh]],
        9,
    );
    Ok((raster, panels))
}

fn measured_bytes(shop: [u32; 2], location: [u32; 2]) -> Result<u64, Box<dyn std::error::Error>> {
    let snapshot = Arc::new(fixture::prices().map_err(|_| "price catalogue")?);
    let (raster, correction) = outlines(shop, location)?;
    let panels = Arc::new(
        correction
            .preview(&raster)
            .map_err(|_| "panel correction")?,
    );
    let preview = ShopPreview::read_capture(fixture::capture(1), panels, &snapshot, &mut Card)
        .ok_or("shop reading")?;
    let selected = select(
        &mut queue().map_err(|_| "fixture queue")?,
        1,
        &snapshot,
        preview,
    )?;
    let draft = SelectedShop::worksheet(&[&selected], GroupingWindow::default(), fixture::NOW)
        .ok_or("worksheet")?
        .draft_evidence()
        .ok_or("draft evidence")?;
    let root = tempfile::tempdir()?;
    let path = root.path().join("panels");
    let mut store =
        PanelCopies::new(path.clone(), 0, |_| Some(u64::MAX)).map_err(|_| "pair directory")?;
    let staged = draft.stage(&mut store).map_err(|_| "pair write")?;
    staged.verify(&store).map_err(|_| "pair verification")?;
    let mut files = path.read_dir()?;
    let file = files.next().ok_or("missing pair")??;
    assert!(files.next().is_none());
    Ok(file.metadata()?.len())
}

#[test]
fn masked_pairs_have_the_measured_lengths_at_all_sampled_sizes()
-> Result<(), Box<dyn std::error::Error>> {
    for (shop, location, length) in [
        ([452, 778], [404, 44], 1_477_816),
        ([546, 1198], [816, 86], 2_897_224),
        ([671, 1245], [946, 87], 3_670_876),
        ([868, 1499], [774, 80], 5_452_296),
        ([868, 1501], [772, 82], 5_464_776),
        ([880, 1500], [766, 84], 5_537_464),
        ([915, 1447], [787, 79], 5_544_800),
        ([933, 1458], [628, 69], 5_614_672),
        ([996, 1496], [769, 79], 6_203_156),
        ([1021, 1510], [745, 73], 6_384_468),
    ] {
        assert_eq!(
            measured_bytes(shop, location)?,
            length,
            "{shop:?} / {location:?}"
        );
    }
    Ok(())
}
