// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure preparation of caller-supplied shop and location geometry.

use crate::exclusions::Exclusions;
use crate::panel_geometry::{
    PanelGeometry, PanelLimits, PanelRefusal, PreparedPanel, PreparedPanels, SourceGeometry,
    SuppliedPanels,
};
use crate::panel_tone::Histogram;
use crate::privacy_mask::PrivacyMask;
use tallyline_shared_kernel::api;
use tallyline_shared_kernel::api::model::{AreaSampleError, ImageRaster, ProjectiveMap};

/// Prepares bounded upright working panels from supplied geometry without altering the source.
///
/// # Errors
/// Refuses invalid geometry, output allocation and work limits without returning partial panels.
pub fn prepare_panels(
    image: &ImageRaster,
    supplied: &SuppliedPanels,
    limits: PanelLimits,
) -> Result<PreparedPanels, PanelRefusal> {
    prepare_pair(
        image,
        [supplied.shop, supplied.location],
        supplied.header,
        supplied.provenance,
        limits,
    )
}

pub(crate) fn prepare_pair<Origin: Copy>(
    image: &ImageRaster,
    [shop, location]: [PanelGeometry; 2],
    header: [[f64; 2]; 4],
    origin: Origin,
    limits: PanelLimits,
) -> Result<PreparedPanels<Origin>, PanelRefusal> {
    validate_output([shop.output, location.output], limits)?;
    let source = [image.width(), image.height()];
    let map = |geometry: PanelGeometry| {
        ProjectiveMap::new(geometry.corners, source, geometry.output)
            .map_err(|_| PanelRefusal::Geometry)
    };
    let shop_map = map(shop)?;
    let location_map = map(location)?;
    ProjectiveMap::new(header, source, [1, 1]).map_err(|_| PanelRefusal::Geometry)?;
    let mask = PrivacyMask::try_new(header, source).ok_or(PanelRefusal::Geometry)?;
    if mask.covers(shop.corners) || mask.covers(location.corners) {
        return Err(PanelRefusal::PrivacyExtent);
    }
    let mut remaining = limits.max_sampled_pixels();
    Ok(PreparedPanels::new(
        prepare(image, shop, shop_map, &mask, &mut remaining)?,
        prepare(image, location, location_map, &mask, &mut remaining)?,
        origin,
    ))
}

pub(crate) fn location_precedes_shop(location: [[f64; 2]; 4], shop: [[f64; 2]; 4]) -> bool {
    location
        .iter()
        .all(|field| shop.iter().all(|edge| field[0] < edge[0]))
}

pub(crate) fn validate_output(
    dimensions: [[u32; 2]; 2],
    limits: PanelLimits,
) -> Result<(), PanelRefusal> {
    if dimensions
        .iter()
        .flatten()
        .any(|value| *value == 0 || *value > limits.max_side())
    {
        return Err(PanelRefusal::OutputLimit);
    }
    let total: u64 = dimensions
        .iter()
        .map(|[width, height]| u64::from(*width) * u64::from(*height))
        .sum();
    if total > limits.max_total_pixels() {
        return Err(PanelRefusal::OutputLimit);
    }
    Ok(())
}
fn prepare(
    image: &ImageRaster,
    geometry: PanelGeometry,
    transform: ProjectiveMap,
    mask: &PrivacyMask,
    remaining: &mut u64,
) -> Result<PreparedPanel, PanelRefusal> {
    let [width, height] = geometry.output;
    let count = width as usize * height as usize;
    let mut exclusions = Exclusions::new(count).ok_or(PanelRefusal::OutputLimit)?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(count)
        .map_err(|_| PanelRefusal::OutputLimit)?;
    let mut histogram = Histogram::new();
    for y in 0..height {
        for x in 0..width {
            let sample = sample(
                [image.width(), image.height()],
                &transform,
                mask,
                [x, y],
                remaining,
                |x, y| {
                    image
                        .argb()
                        .get(y as usize * image.width() as usize + x as usize)
                        .copied()
                },
            )?;
            if sample.masked {
                exclusions
                    .exclude(pixels.len())
                    .ok_or(PanelRefusal::OutputLimit)?;
            } else {
                histogram.observe(sample.pixel);
            }
            pixels.push(sample.pixel);
        }
    }
    let raster = ImageRaster::new(width, height, pixels).map_err(|_| PanelRefusal::Geometry)?;
    Ok(PreparedPanel::new(
        raster,
        transform,
        histogram.measured(),
        exclusions,
    ))
}

struct Sample {
    pixel: u32,
    masked: bool,
}

fn sample(
    [width, height]: [u32; 2],
    transform: &ProjectiveMap,
    mask: &PrivacyMask,
    [x, y]: [u32; 2],
    remaining: &mut u64,
    read: impl Fn(u32, u32) -> Option<u32>,
) -> Result<Sample, PanelRefusal> {
    let mut masked = false;
    let pixel = |x, y| {
        if mask.excludes(x, y) {
            masked = true;
            Some(0xff00_0000)
        } else {
            read(x, y)
        }
    };
    let mut footprint = [[0.; 2]; 4];
    for (point, [x, y]) in
        footprint
            .iter_mut()
            .zip([[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]])
    {
        *point = transform
            .to_source([f64::from(x), f64::from(y)])
            .ok_or(PanelRefusal::Geometry)?;
        point[0] = point[0].clamp(0., f64::from(width));
        point[1] = point[1].clamp(0., f64::from(height));
    }
    let distance = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let minifying = footprint
        .iter()
        .zip(footprint.iter().cycle().skip(1))
        .any(|(a, b)| distance(*a, *b) > 1. + 1e-9);
    let pixel = if minifying {
        api::sample_area([width, height], footprint, remaining, pixel).map_err(
            |error| match error {
                AreaSampleError::Geometry => PanelRefusal::Geometry,
                AreaSampleError::WorkLimit => PanelRefusal::SamplingLimit,
            },
        )
    } else {
        *remaining = remaining
            .checked_sub(4)
            .ok_or(PanelRefusal::SamplingLimit)?;
        let source = transform
            .to_source([f64::from(x) + 0.5, f64::from(y) + 0.5])
            .ok_or(PanelRefusal::Geometry)?;
        api::sample_bilinear([width, height], [source[0] - 0.5, source[1] - 0.5], pixel)
            .map_err(|_| PanelRefusal::Geometry)
    }?;
    Ok(Sample { pixel, masked })
}

impl SourceGeometry {
    /// Measures the list position from a verified masked shop at its saved resolution.
    ///
    /// # Errors
    /// Refuses mismatched dimensions, invalid mappings and excessive sampling work.
    pub fn saved_scroll(
        &self,
        shop: ImageRaster,
    ) -> Result<Option<crate::scroll_thumb::ScrollThumb>, PanelRefusal> {
        if self.shop_dimensions() != [shop.width(), shop.height()] {
            return Err(PanelRefusal::Geometry);
        }
        let source = self.dimensions();
        let corners = self.shop().map(|point| point.map(f64::from));
        let transform = ProjectiveMap::new(corners, source, self.shop_dimensions())
            .map_err(|_| PanelRefusal::Geometry)?;
        let bottom = f64::from(self.header_bottom());
        let mask = PrivacyMask::boundary([0., bottom], [f64::from(source[0]), bottom])
            .ok_or(PanelRefusal::Geometry)?;
        let mut remaining = PanelLimits::default().max_sampled_pixels();
        let mut exclusions = Exclusions::new(shop.argb().len()).ok_or(PanelRefusal::OutputLimit)?;
        let mut histogram = Histogram::new();

        let clear = corners.iter().all(|[_, y]| *y >= bottom + 2.);
        for (index, &pixel) in shop.argb().iter().enumerate() {
            if !clear {
                let index32 = u32::try_from(index).map_err(|_| PanelRefusal::OutputLimit)?;
                let position = [index32 % shop.width(), index32 / shop.width()];

                if sample(
                    source,
                    &transform,
                    &mask,
                    position,
                    &mut remaining,
                    |_, _| Some(0),
                )?
                .masked
                {
                    exclusions.exclude(index).ok_or(PanelRefusal::OutputLimit)?;
                    continue;
                }
            }
            histogram.observe(pixel);
        }
        let panel = PreparedPanel::new(shop, transform, histogram.measured(), exclusions);
        Ok(crate::scroll_track::measure(&panel))
    }
}
