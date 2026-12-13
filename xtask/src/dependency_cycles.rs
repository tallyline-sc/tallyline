// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic cycle paths for directed workspace and module dependencies.

use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn paths<'a>(graph: &BTreeMap<&'a str, BTreeSet<&'a str>>) -> Vec<String> {
    let mut stack = Vec::new();
    let mut visited = BTreeSet::new();
    let mut result = Vec::new();
    for &name in graph.keys() {
        visit(name, graph, &mut stack, &mut visited, &mut result);
    }
    result
}

fn visit<'a>(
    name: &'a str,
    graph: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    stack: &mut Vec<&'a str>,
    visited: &mut BTreeSet<&'a str>,
    result: &mut Vec<String>,
) {
    if visited.contains(name) {
        return;
    }
    if let Some(cycle) = stack
        .iter()
        .position(|&entry| entry == name)
        .and_then(|start| stack.get(start..))
    {
        result.push(format!("{} -> {name}", cycle.join(" -> ")));
        return;
    }
    stack.push(name);
    if let Some(edges) = graph.get(name) {
        for dependency in edges {
            visit(dependency, graph, stack, visited, result);
        }
    }
    stack.pop();
    visited.insert(name);
}
