// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dependencies from private module imports with explicit roots in each Cargo target.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::architecture::Violation;
use crate::guard::SourceFile;
use crate::module_sources::{Files, Imports, ROOT};
use crate::{dependency_cycles, module_sources, workspace};

/// Checks private module imports rooted at `crate`, `self` or `super` in each library and binary.
#[must_use]
pub fn violations(metadata: &str, files: &[SourceFile]) -> Vec<Violation> {
    let document = match serde_json::from_str::<Value>(metadata) {
        Ok(document) => document,
        Err(error) => return vec![Violation(error.to_string())],
    };
    let members = match workspace::members(&document) {
        Ok(members) => members,
        Err(message) => return vec![Violation(message)],
    };
    let Some(root) = document.get("workspace_root").and_then(Value::as_str) else {
        return vec![Violation("missing workspace root".to_owned())];
    };
    let sources: Files = files
        .iter()
        .map(|file| (Path::new(&file.path), file))
        .collect();
    let mut findings = Vec::new();
    for (name, package) in members {
        let Some(targets) = package.get("targets").and_then(Value::as_array) else {
            findings.push(Violation(format!("{name}: missing targets")));
            continue;
        };
        for target in targets {
            if !target
                .get("kind")
                .and_then(Value::as_array)
                .is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin" || kind == "lib"))
            {
                continue;
            }
            let Some(path) = target
                .get("src_path")
                .and_then(Value::as_str)
                .and_then(|path| Path::new(path).strip_prefix(root).ok())
            else {
                findings.push(Violation(format!("{name}: missing workspace target path")));
                continue;
            };
            match module_sources::collect(path, &sources) {
                Ok(imports) => {
                    for cycle in cycles(&imports) {
                        findings.push(Violation(format!(
                            "{name} ({}): module cycle {cycle}",
                            path.display()
                        )));
                    }
                }
                Err(message) => findings.push(Violation(format!("{name}: {message}"))),
            }
        }
    }
    findings
}

fn cycles(imports: &Imports) -> Vec<String> {
    let mut graph = BTreeMap::new();
    for (module, targets) in &imports.modules {
        let mut edges = BTreeSet::new();
        for target in targets {
            let first = target
                .split_once("::")
                .map_or(target.as_str(), |(name, _)| name);
            if first.is_empty() || imports.root_items.contains(first) {
                if module != ROOT {
                    edges.insert(ROOT);
                }
                continue;
            }
            let mut path = target.as_str();
            while !path.is_empty() {
                if imports.modules.contains_key(path) {
                    if path != module {
                        edges.insert(path);
                    }
                    break;
                }
                let Some((parent, _)) = path.rsplit_once("::") else {
                    break;
                };
                path = parent;
            }
        }
        graph.insert(module.as_str(), edges);
    }
    dependency_cycles::paths(&graph)
}
