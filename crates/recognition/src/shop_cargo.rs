// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Located cargo digits from the same masked shop pass as the section headings.

use crate::card_layout::{CaptureLayout, CompleteCard};
use crate::cargo_boxes::{self, CargoBoxes, Placement, Run};
use crate::cargo_observation::{self, CargoObservation};
use crate::layout_refusal::LayoutRefusal;
use crate::panel_geometry::PreparedPanels;
use tallyline_reference_data::api::model::LocationEvidence;
use tallyline_shared_kernel::api::model::{ContainerSize, TradeSide};

#[derive(Debug, PartialEq)]
pub(crate) struct Reading {
    empty_strip: bool,
    boxes: CargoBoxes,
    sizes: Option<Vec<ContainerSize>>,
}

impl Reading {
    pub(crate) fn preview_sizes(&self) -> Option<&[ContainerSize]> {
        self.sizes.as_deref().filter(|sizes| {
            self.boxes == CargoBoxes::Count(sizes.len()) && cargo_observation::contiguous(sizes)
        })
    }

    pub(crate) fn observation(
        &self,
        side: TradeSide,
        selector: LocationEvidence<'_>,
    ) -> Option<CargoObservation<'_>> {
        if self.empty_strip && side == TradeSide::Buy && selector.is_inventory_prompt() {
            return None;
        }
        Some(CargoObservation::located(self.sizes.as_deref(), self.boxes))
    }
}

struct Fragment {
    left: f64,
    right: f64,
    sizes: Vec<ContainerSize>,
}

pub(crate) struct Strip {
    run: Run,
    fragments: Option<Vec<Fragment>>,
}

impl Strip {
    pub(crate) fn prepare(
        layout: &CaptureLayout,
        panels: &PreparedPanels<impl Copy>,
    ) -> Result<Vec<Self>, LayoutRefusal> {
        Ok(layout
            .cargo_runs(panels)?
            .map(|(_, run)| Self {
                run,
                fragments: Some(Vec::new()),
            })
            .collect())
    }

    /// Records even partial intersections and returns whether this line touches the strip.
    pub(crate) fn observe(
        &mut self,
        card: &CompleteCard,
        width: f64,
        text: &str,
        corners: [[f64; 2]; 4],
    ) -> bool {
        match cargo_boxes::placement(card, width, corners) {
            Placement::Outside => return false,
            Placement::Partial => {
                self.fragments = None;
                return true;
            }
            Placement::Inside => {}
        }
        let Some(parts) = &mut self.fragments else {
            return true;
        };
        let Some(sizes) = cargo_observation::literals(text) else {
            self.fragments = None;
            return true;
        };
        if parts.len() >= ContainerSize::ALL.len() {
            self.fragments = None;
            return true;
        }
        let [a, b, c, d] = corners;
        parts.push(Fragment {
            left: a[0].min(d[0]),
            right: b[0].max(c[0]),
            sizes,
        });
        true
    }

    pub(crate) fn finish(self) -> Reading {
        Reading {
            empty_strip: matches!(self.run, Run::Uniform)
                && self.fragments.as_ref().is_some_and(Vec::is_empty),
            boxes: self.run.count(),
            sizes: self.fragments.and_then(|parts| merge(parts, &self.run)),
        }
    }
}

fn merge(mut parts: Vec<Fragment>, run: &Run) -> Option<Vec<ContainerSize>> {
    parts.sort_unstable_by(|a, b| a.left.total_cmp(&b.left));
    if parts.is_empty() || parts.array_windows().any(|[a, b]| a.right > b.left) {
        return None;
    }
    let mut sizes = Vec::new();
    let mut next = 0;
    for part in parts {
        if let Some(cells) = run.cells() {
            let first = cells.iter().position(|cell| cell.contains(&part.left))?;
            let last = cells
                .iter()
                .position(|cell| cell.start < part.right && part.right <= cell.end)?;
            if first < next || last < first || last - first + 1 != part.sizes.len() {
                return None;
            }
            next = last + 1;
        }
        if sizes.len() + part.sizes.len() > ContainerSize::ALL.len() {
            return None;
        }
        sizes.extend(part.sizes);
    }
    Some(sizes)
}
