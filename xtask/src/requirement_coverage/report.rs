// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Coverage of mandatory parts by successful tests and named external checks.

use std::collections::BTreeSet;

use super::plan;
use crate::tags::{self, Tag};

/// Successful libtest cases from this check.
#[derive(Default)]
pub struct PassedTests {
    names: BTreeSet<String>,
}

impl PassedTests {
    /// Records a successful case from one line of libtest's pretty output.
    pub fn observe(&mut self, line: &str) {
        if let Some(name) = line
            .strip_prefix("test ")
            .and_then(|s| s.strip_suffix(" ... ok"))
        {
            self.names.insert(name.to_owned());
        }
    }

    fn listed_tags(&self, listing: &str) -> Result<BTreeSet<Tag>, String> {
        let mut tested = BTreeSet::new();
        for name in listing
            .lines()
            .filter_map(|line| line.strip_suffix(": test"))
        {
            if self.names.contains(name) {
                tested.extend(tags::parse_test_name(name).map_err(|e| format!("{name}: {e:?}"))?);
            }
        }
        Ok(tested)
    }
}

/// A mandatory part without its required evidence.
#[derive(Debug)]
pub struct Gap<'a> {
    /// Milestone named in the roadmap.
    pub milestone: &'a str,
    /// Whether this gap blocks the build.
    pub blocking: bool,
    /// Exact requirement part.
    pub tag: Tag,
}

/// Coverage results for one workspace run.
pub struct Report<'a> {
    /// Number of mandatory parts in the plan.
    pub mandatory: usize,
    /// Mandatory parts with a passing test in the workspace run.
    pub tested: usize,
    /// Mandatory parts with a named external method, including those also tested.
    pub external: usize,
    missing: Vec<Gap<'a>>,
}

impl Report<'_> {
    /// Whether every completed milestone has a method for each mandatory part.
    #[must_use]
    pub fn passes(&self) -> bool {
        !self.missing.iter().any(|gap| gap.blocking)
    }

    /// Lists missing parts in requirement order.
    pub fn gaps(&self) -> impl Iterator<Item = &Gap<'_>> {
        self.missing.iter()
    }
}

/// Compares the planning tables with one workspace test run.
///
/// # Errors
/// Returns an error for inconsistent or malformed planning data.
pub fn assess<'a>(
    requirements: &str,
    roadmap: &'a str,
    listing: &str,
    passed: &PassedTests,
) -> Result<Report<'a>, String> {
    let plan = plan::read(requirements, roadmap)?;
    let tested = passed.listed_tags(listing)?;
    let mut report = Report {
        mandatory: plan.assignments.len(),
        tested: 0,
        external: plan.external.len(),
        missing: Vec::new(),
    };
    for (tag, milestone) in plan.assignments {
        if tested.contains(&tag) {
            report.tested += 1;
        } else if plan.external.get(&tag) != Some(&plan::Method::External) {
            report.missing.push(Gap {
                milestone: milestone.name,
                blocking: milestone.completed,
                tag,
            });
        }
    }
    Ok(report)
}
