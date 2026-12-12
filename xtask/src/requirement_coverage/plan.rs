// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Roadmap assignments and named verification methods.

use std::collections::{BTreeMap, BTreeSet};

use crate::registry;
use crate::requirement::RequirementId;
use crate::tags::Tag;

pub(super) struct Milestone<'a> {
    pub name: &'a str,
    pub completed: bool,
}

pub(super) struct Plan<'a> {
    pub assignments: BTreeMap<Tag, Milestone<'a>>,
    pub external: BTreeMap<Tag, Method>,
}

pub(super) fn read<'a>(requirements: &str, roadmap: &'a str) -> Result<Plan<'a>, String> {
    let section = roadmap
        .split_once("## Requirement coverage")
        .ok_or("missing requirement coverage section")?
        .1;
    let section = section
        .split_once("\n## ")
        .map_or(section, |(body, _)| body);
    let (schedule, checks) = section
        .split_once("### Verified outside the test suite")
        .ok_or("missing external verification section")?;
    let assignments = assignments(schedule, &priorities(requirements)?)?;
    let external = external_checks(checks)?;
    for tag in external.keys() {
        if !assignments.contains_key(tag) {
            return Err(format!("unassigned external check for {tag}"));
        }
    }
    Ok(Plan {
        assignments,
        external,
    })
}

fn assignments<'a>(
    text: &'a str,
    priorities: &BTreeMap<RequirementId, Priority>,
) -> Result<BTreeMap<Tag, Milestone<'a>>, String> {
    let mut names = BTreeSet::new();
    let mut assigned = BTreeSet::new();
    let mut required = BTreeMap::new();
    let mut split = BTreeMap::new();
    for row in table(text, "| Milestone | Status | Requirements |")? {
        let [name, status, parts] = cells(row)?;
        if !names.insert(name) {
            return Err(format!("duplicate milestone {name}"));
        }
        let completed = match status {
            "open" => false,
            "completed" => true,
            _ => return Err(format!("invalid status for {name}")),
        };
        for part in tags(parts, priorities.len())? {
            let priority = priorities
                .get(&part.id)
                .ok_or_else(|| format!("unknown {part}"))?;
            let qualified = part.qualifier.is_some();
            if split
                .insert(part.id.clone(), qualified)
                .is_some_and(|prior| prior != qualified)
            {
                return Err(format!("mixed split and unsplit parts for {}", part.id));
            }
            if !assigned.insert(part.clone()) {
                return Err(format!("duplicate assignment for {part}"));
            }
            if priority.mandatory(&part) {
                required.insert(part, Milestone { name, completed });
            }
        }
    }
    for (id, priority) in priorities {
        if !matches!(priority, Priority::Optional) && !required.keys().any(|tag| tag.id == *id) {
            return Err(format!("missing mandatory assignment for {id}"));
        }
    }
    Ok(required)
}

#[derive(PartialEq, Eq)]
pub(super) enum Method {
    External,
    Both,
}

fn external_checks(text: &str) -> Result<BTreeMap<Tag, Method>, String> {
    let mut external = BTreeMap::new();
    for row in table(text, "| Requirement | Verified by |")? {
        let [parts, method] = cells(row)?;
        let mut parts = parts.split(", ");
        let first = parts.next().ok_or("missing external requirement")?;
        let (id, rest) = RequirementId::parse_prefix(first).ok_or("invalid external ID")?;
        for suffix in std::iter::once(rest.trim()).chain(parts) {
            let qualifier = if suffix.is_empty() {
                None
            } else {
                let value = suffix
                    .strip_prefix("`:")
                    .and_then(|s| s.strip_suffix('`'))
                    .ok_or("invalid external qualifier")?;
                Some(value.to_owned())
            };
            let part = Tag {
                id: id.clone(),
                qualifier,
            };
            let scope = if let Some(detail) = method.strip_prefix("**Also test**") {
                if detail.trim().is_empty() {
                    return Err(format!("missing external method for {part}"));
                }
                Method::Both
            } else {
                Method::External
            };
            if external.insert(part, scope).is_some() {
                return Err(format!("duplicate external check for {id}"));
            }
        }
    }
    Ok(external)
}

enum Priority {
    Must,
    ModelOnly,
    Optional,
}

impl Priority {
    fn mandatory(&self, tag: &Tag) -> bool {
        match self {
            Self::Must => true,
            Self::ModelOnly => tag.qualifier.as_deref() == Some("model"),
            Self::Optional => false,
        }
    }
}

fn priorities(text: &str) -> Result<BTreeMap<RequirementId, Priority>, String> {
    let mut priorities = BTreeMap::new();
    for row in registry::requirement_rows(text) {
        let [key, _, priority] = cells(row)?;
        let (id, "") = RequirementId::parse_prefix(key).ok_or("invalid requirement ID")? else {
            return Err(format!("invalid requirement {key}"));
        };
        let level = match priority {
            "M" => Priority::Must,
            "M (model) / C (UI)" => Priority::ModelOnly,
            "S" | "C" | "C (decision by project owner, cost)" | "–" => Priority::Optional,
            _ => return Err(format!("unknown priority for {id}")),
        };
        if priorities.insert(id, level).is_some() {
            return Err(format!("duplicate requirement {key}"));
        }
    }
    if priorities.is_empty() {
        return Err("no requirements found".to_owned());
    }
    Ok(priorities)
}

fn tags(mut text: &str, limit: usize) -> Result<Vec<Tag>, String> {
    let mut parts = Vec::new();
    loop {
        let (first, rest) = RequirementId::parse_prefix(text).ok_or("invalid assignment ID")?;
        let (ids, rest) =
            registry::range_members(first, rest, limit).ok_or("invalid requirement range")?;
        let (qualifier, rest) = part_suffix(rest)?;
        for id in ids {
            parts.push(Tag {
                id,
                qualifier: qualifier.map(str::to_owned),
            });
        }
        let rest = if let Some(note) = rest.strip_prefix(" (") {
            note.split_once(')').ok_or("unclosed assignment note")?.1
        } else {
            rest
        };
        if rest.is_empty() {
            return Ok(parts);
        }
        text = rest
            .strip_prefix(", ")
            .ok_or_else(|| format!("invalid assignment suffix {rest}"))?;
    }
}

fn part_suffix(rest: &str) -> Result<(Option<&str>, &str), String> {
    let (qualifier, tail) = if let Some(token) = rest.strip_prefix(" `:") {
        token.split_once('`').ok_or("unterminated qualifier")?
    } else if let Some(token) = rest.strip_prefix(':') {
        token.split_at(token.find([' ', ',']).unwrap_or(token.len()))
    } else {
        return Ok((None, rest));
    };
    if qualifier
        .split('-')
        .any(|word| word.is_empty() || !word.chars().all(|c| c.is_ascii_lowercase()))
    {
        return Err(format!("invalid qualifier {qualifier}"));
    }
    Ok((Some(qualifier), tail))
}

fn table<'a>(text: &'a str, header: &str) -> Result<impl Iterator<Item = &'a str>, String> {
    let mut rows = text.lines();
    rows.find(|line| *line == header)
        .ok_or_else(|| format!("missing {header}"))?;
    let divider = rows.next().ok_or("missing table separator")?;
    if !divider.starts_with("|---|") {
        return Err(format!("missing separator for {header}"));
    }
    Ok(rows.take_while(|line| line.starts_with('|')))
}

fn cells<const N: usize>(row: &str) -> Result<[&str; N], String> {
    let fields = row
        .strip_prefix('|')
        .and_then(|row| row.strip_suffix('|'))
        .ok_or("unfinished roadmap row")?
        .split('|')
        .map(str::trim)
        .collect::<Vec<_>>();
    if fields.contains(&"") {
        return Err("empty planning field".to_owned());
    }
    fields
        .try_into()
        .map_err(|_| format!("expected {N} roadmap columns"))
}
