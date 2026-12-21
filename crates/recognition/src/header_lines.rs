// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Locates complete and split section labels between shop cards.

use crate::shop_header::{Expansion, Section, SectionHeader};

#[derive(Clone, Copy)]
struct Bounds {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    preceding: usize,
}

impl Bounds {
    fn overlaps(self, other: Self) -> bool {
        self.preceding == other.preceding && self.top < other.bottom && other.top < self.bottom
    }

    fn aligned(self, marker: Self) -> bool {
        self.right < marker.left && self.overlaps(marker)
    }

    fn height(self) -> f64 {
        self.bottom - self.top
    }

    fn same_line(self, other: Self) -> bool {
        let overlap = self.bottom.min(other.bottom) - self.top.max(other.top);
        self.preceding == other.preceding && 3. * overlap >= 2. * self.height().max(other.height())
    }

    fn joined(self, tail: Self) -> Option<Self> {
        if !self.same_line(tail)
            || self.left >= tail.left
            || self.right >= tail.right
            || (tail.left - self.right).abs() * 2. > self.height().min(tail.height())
        {
            return None;
        }
        Some(Self {
            right: tail.right,
            top: self.top.min(tail.top),
            bottom: self.bottom.max(tail.bottom),
            ..self
        })
    }
}

#[derive(Clone, Copy)]
enum Fragment {
    Prefix(Expansion),
    Tail(Section, Expansion),
    Other,
}

impl Fragment {
    fn recognise(text: &str, expansion: Expansion) -> Self {
        let word = text.trim_matches(' ');
        if word.eq_ignore_ascii_case("IN") {
            Self::Prefix(expansion)
        } else if word.eq_ignore_ascii_case("STOCK") {
            Self::Tail(Section::InStock, expansion)
        } else if word.eq_ignore_ascii_case("DEMAND") {
            Self::Tail(Section::InDemand, expansion)
        } else {
            Self::Other
        }
    }
}

#[derive(Default)]
pub(crate) struct HeaderLines {
    labels: Vec<(Option<SectionHeader>, Bounds)>,
    markers: Vec<(Expansion, Bounds)>,
    fragments: Vec<(Fragment, Bounds)>,
}

impl HeaderLines {
    pub(crate) fn observe(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        preceding: usize,
        width: f64,
        permitted: bool,
    ) {
        let [a, b, c, d] = corners;
        let bounds = Bounds {
            left: a[0].min(d[0]),
            right: b[0].max(c[0]),
            top: a[1].min(b[1]),
            bottom: c[1].max(d[1]),
            preceding,
        };
        let (label, expansion) = Expansion::split(text);
        if label.is_empty() && expansion != Expansion::Unknown {
            self.markers.push((expansion, bounds));
            return;
        }
        let inset = Section::at_inset(corners, width);
        if permitted && let Some(section) = Section::recognise(label) {
            self.labels.push((
                Some(SectionHeader {
                    section,
                    expansion,
                    top: bounds.top,
                }),
                bounds,
            ));
        } else {
            let fragment = if inset {
                Fragment::recognise(label, expansion)
            } else {
                Fragment::Other
            };
            self.fragments.push((fragment, bounds));
        }
    }

    fn pair_fragments(&mut self, width: f64) {
        for &(part, first) in &self.fragments {
            let Fragment::Prefix(prefix) = part else {
                continue;
            };
            let mut candidates = self.fragments.iter().filter_map(|&(part, tail)| {
                let Fragment::Tail(section, suffix) = part else {
                    return None;
                };
                Some((section, suffix, tail, first.joined(tail)?))
            });
            let Some((section, suffix, tail, mut span)) = candidates.next() else {
                continue;
            };
            for (_, _, _, other) in candidates {
                span.top = span.top.min(other.top);
                span.bottom = span.bottom.max(other.bottom);
                span.right = span.right.max(other.right);
            }
            let label = match (prefix, suffix) {
                (Expansion::Unknown, Expansion::Unknown) => {
                    self.split_toggle(width, first, tail, span)
                }
                _ => None,
            }
            .map(|expansion| SectionHeader {
                section,
                expansion,
                top: span.top,
            });
            self.labels.push((label, span));
        }
    }

    fn split_toggle(
        &self,
        width: f64,
        first: Bounds,
        tail: Bounds,
        span: Bounds,
    ) -> Option<Expansion> {
        const TOGGLE_START: f64 = 0.85;
        let mut toggles = self
            .markers
            .iter()
            .filter(|(_, marker)| span.overlaps(*marker));
        let &(state, toggle) = toggles.next()?;
        let isolated = |line: Bounds| {
            self.fragments
                .iter()
                .filter(|(_, part)| line.overlaps(*part))
                .take(3)
                .count()
                == 2
        };
        (toggles.next().is_none()
            && toggle.left >= width * TOGGLE_START
            && tail.right < toggle.left
            && first.same_line(toggle)
            && tail.same_line(toggle)
            && isolated(span)
            && isolated(toggle)
            && !self.labels.iter().any(|(_, other)| other.aligned(toggle)))
        .then_some(state)
    }

    pub(crate) fn ordered(mut self, width: f64) -> Vec<LocatedHeader> {
        self.pair_fragments(width);
        self.labels.sort_by(|(_, a), (_, b)| {
            a.preceding
                .cmp(&b.preceding)
                .then_with(|| a.top.total_cmp(&b.top))
        });
        for (marker, bounds) in self.markers {
            let shared = self
                .labels
                .iter()
                .filter(|(_, label)| label.aligned(bounds))
                .nth(1)
                .is_some();
            for header in self
                .labels
                .iter_mut()
                .filter(|(_, label)| label.aligned(bounds))
                .filter_map(|(header, _)| header.as_mut())
            {
                header.expansion = match header.expansion {
                    _ if shared => Expansion::Conflict,
                    Expansion::Unknown => marker,
                    known if known == marker => known,
                    Expansion::Expanded | Expansion::Collapsed | Expansion::Conflict => {
                        Expansion::Conflict
                    }
                };
            }
        }
        let mut previous: Option<Bounds> = None;
        self.labels
            .into_iter()
            .map(|(header, bounds)| {
                let mut extent = bounds;
                let mut contested = header.is_none();
                if let Some(last) = previous
                    && last.preceding == bounds.preceding
                {
                    contested |= last.bottom > bounds.top;
                    extent.bottom = last.bottom.max(bounds.bottom);
                }
                previous = Some(extent);
                LocatedHeader {
                    header,
                    top: bounds.top,
                    bottom: extent.bottom,
                    preceding: bounds.preceding,
                    contested,
                }
            })
            .collect()
    }
}

pub(crate) struct LocatedHeader {
    pub(crate) header: Option<SectionHeader>,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
    pub(crate) preceding: usize,
    pub(crate) contested: bool,
}
