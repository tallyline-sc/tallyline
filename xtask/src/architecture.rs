// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo metadata checks for the architecture context map.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::workspace;

/// A violation of the documented Cargo context map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation(pub String);

/// Checks workspace dependency edges in `cargo metadata` JSON.
#[must_use]
pub fn violations(metadata: &str) -> Vec<Violation> {
    let Ok(document) = serde_json::from_str::<Value>(metadata) else {
        return vec![Violation("cargo metadata is not valid JSON".to_owned())];
    };
    let members = match workspace::members(&document) {
        Ok(members) if members.is_empty() => {
            return vec![Violation("cargo workspace has no members".to_owned())];
        }
        Ok(members) => members,
        Err(message) => return vec![Violation(message)],
    };
    let mut result = Vec::new();
    let mut graph = BTreeMap::new();
    for (&name, package) in &members {
        graph.insert(name, production_edges(name, package, &members, &mut result));
    }

    for (name, edges) in &graph {
        if let Some(allowed) = allowed_edges(name) {
            for dependency in edges.iter().filter(|edge| !allowed.contains(edge)) {
                result.push(Violation(format!(
                    "{name} has dependency outside the context map: {dependency}"
                )));
            }
        } else {
            result.push(Violation(format!("unclassified workspace crate {name}")));
        }
        if is_adapter(name) {
            for dependency in edges.iter().filter(|dependency| is_adapter(dependency)) {
                result.push(Violation(format!(
                    "adapter {name} depends on adapter {dependency}"
                )));
            }
        }
        if *name == "tallyline-submission" && edges.contains("tallyline-reporting") {
            result.push(Violation(
                "submission must not depend on reporting; use workflows".to_owned(),
            ));
        }
    }

    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for name in graph.keys().copied() {
        visit(name, &graph, &mut visiting, &mut visited, &mut result);
    }
    result.sort_by(|left, right| left.0.cmp(&right.0));
    result.dedup();
    result
}

fn production_edges<'a>(
    name: &str,
    package: &'a Value,
    members: &BTreeMap<&str, &Value>,
    result: &mut Vec<Violation>,
) -> BTreeSet<&'a str> {
    let mut edges = BTreeSet::new();
    let Some(dependencies) = package["dependencies"].as_array() else {
        result.push(Violation(format!("{name} has no dependencies array")));
        return edges;
    };
    for dependency in dependencies {
        let Some(dep_name) = dependency["name"].as_str().filter(|name| !name.is_empty()) else {
            result.push(Violation(format!("{name} has a dependency without a name")));
            continue;
        };
        let member = members.get(dep_name).copied();
        let local = member.is_some();
        if !target_matches(dependency, member) {
            result.push(Violation(format!(
                "{name} has a dependency outside the declared workspace: {dep_name}"
            )));
            continue;
        }
        match &dependency["kind"] {
            Value::String(kind) if kind == "dev" => {
                if !test_edge_allowed(name, dep_name, local) {
                    result.push(Violation(format!(
                        "{name} has development dependency outside the context map: {dep_name}"
                    )));
                }
                continue;
            }
            Value::Null => {}
            Value::String(kind) if kind == "build" => {}
            Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => {
                result.push(Violation(format!(
                    "{name} has an invalid dependency kind for {dep_name}"
                )));
                continue;
            }
        }
        if local {
            edges.insert(dep_name);
        } else if is_core(name) && !PURE_CORE_DEPENDENCIES.contains(&dep_name) {
            result.push(Violation(format!(
                "core crate {name} has forbidden external dependency {dep_name}"
            )));
        }
    }
    edges
}

const PURE_CORE_DEPENDENCIES: &[&str] = &["tracing", "rust_decimal"];

pub(crate) fn is_core(name: &str) -> bool {
    matches!(
        name,
        "tallyline-shared-kernel"
            | "tallyline-game"
            | "tallyline-reference-data"
            | "tallyline-capture"
            | "tallyline-recognition"
            | "tallyline-reporting"
            | "tallyline-submission"
            | "tallyline-workflows"
    )
}

fn is_adapter(name: &str) -> bool {
    name.starts_with("tallyline-adapter-")
}

fn target_matches(dependency: &Value, member: Option<&Value>) -> bool {
    let Some(package) = member else {
        return dependency["path"].is_null();
    };
    if !dependency["source"].is_null() {
        return false;
    }
    if dependency["path"].is_null() && package["manifest_path"].is_null() {
        return true;
    }
    let Some(path) = dependency["path"].as_str() else {
        return false;
    };
    package["manifest_path"].as_str().is_some_and(|manifest| {
        let manifest = Path::new(manifest);
        manifest
            .file_name()
            .is_some_and(|name| name == "Cargo.toml")
            && manifest.parent() == Some(Path::new(path))
    })
}

fn core_test_tool(owner: &str, dependency: &str) -> bool {
    PURE_CORE_DEPENDENCIES.contains(&dependency)
        || matches!(
            (owner, dependency),
            ("tallyline-recognition", "proptest")
                | ("tallyline-submission", "tokio")
                | (
                    "tallyline-workflows",
                    "rusqlite" | "tempfile" | "tokio" | "wiremock"
                )
        )
}

fn test_edge_allowed(owner: &str, dependency: &str, local: bool) -> bool {
    if !local {
        return !is_core(owner) || core_test_tool(owner, dependency);
    }
    if owner == "tallyline-workflows"
        && matches!(
            dependency,
            "tallyline-adapter-storage" | "tallyline-adapter-files" | "tallyline-adapter-platform"
        )
    {
        return true;
    }
    allowed_edges(owner).is_some_and(|allowed| allowed.contains(&dependency))
}

fn allowed_edges(name: &str) -> Option<&'static [&'static str]> {
    let allowed: &[&str] = match name {
        "xtask" => &[],
        "tallyline-shared-kernel" => &[],
        "tallyline-game" | "tallyline-reference-data" => &["tallyline-shared-kernel"],
        "tallyline-capture" => &["tallyline-game", "tallyline-shared-kernel"],
        "tallyline-recognition" => &[
            "tallyline-reference-data",
            "tallyline-game",
            "tallyline-shared-kernel",
        ],
        "tallyline-reporting" => &[
            "tallyline-recognition",
            "tallyline-reference-data",
            "tallyline-game",
            "tallyline-shared-kernel",
        ],
        "tallyline-submission" => &[
            "tallyline-reference-data",
            "tallyline-game",
            "tallyline-shared-kernel",
        ],
        "tallyline-workflows" => &[
            "tallyline-capture",
            "tallyline-recognition",
            "tallyline-reporting",
            "tallyline-submission",
            "tallyline-reference-data",
            "tallyline-game",
            "tallyline-shared-kernel",
        ],
        "tallyline-ui" => &[
            "tallyline-egui",
            "tallyline-workflows",
            "tallyline-capture",
            "tallyline-recognition",
            "tallyline-reporting",
            "tallyline-submission",
            "tallyline-reference-data",
            "tallyline-game",
            "tallyline-shared-kernel",
        ],
        "tallyline-egui" => &[],
        "tallyline-app" => &[
            "tallyline-shared-kernel",
            "tallyline-game",
            "tallyline-reference-data",
            "tallyline-capture",
            "tallyline-recognition",
            "tallyline-reporting",
            "tallyline-submission",
            "tallyline-workflows",
            "tallyline-ui",
            "tallyline-egui",
            "tallyline-adapter-uex",
            "tallyline-adapter-storage",
            "tallyline-adapter-ocr",
            "tallyline-adapter-vlm",
            "tallyline-adapter-files",
            "tallyline-adapter-platform",
        ],
        "ocr-eval" => &[
            "tallyline-shared-kernel",
            "tallyline-recognition",
            "tallyline-reference-data",
            "tallyline-adapter-ocr",
            "tallyline-adapter-vlm",
            "tallyline-adapter-files",
            "tallyline-adapter-uex",
        ],
        "tallyline-adapter-uex" => &[
            "tallyline-shared-kernel",
            "tallyline-reference-data",
            "tallyline-submission",
        ],
        "tallyline-adapter-storage" => &[
            "tallyline-shared-kernel",
            "tallyline-game",
            "tallyline-reference-data",
            "tallyline-capture",
            "tallyline-recognition",
            "tallyline-reporting",
            "tallyline-submission",
            "tallyline-workflows",
        ],
        "tallyline-adapter-ocr" | "tallyline-adapter-vlm" => {
            &["tallyline-shared-kernel", "tallyline-recognition"]
        }
        "tallyline-adapter-files" => &[
            "tallyline-shared-kernel",
            "tallyline-capture",
            "tallyline-game",
            "tallyline-reporting",
            "tallyline-workflows",
        ],
        "tallyline-adapter-platform" => &[
            "tallyline-shared-kernel",
            "tallyline-game",
            "tallyline-submission",
            "tallyline-workflows",
        ],
        _ => return None,
    };
    Some(allowed)
}

fn visit<'a>(
    name: &'a str,
    graph: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    visiting: &mut BTreeSet<&'a str>,
    visited: &mut BTreeSet<&'a str>,
    result: &mut Vec<Violation>,
) {
    if visited.contains(name) {
        return;
    }
    if !visiting.insert(name) {
        result.push(Violation(format!("dependency cycle includes {name}")));
        return;
    }
    if let Some(edges) = graph.get(name) {
        for dependency in edges {
            visit(dependency, graph, visiting, visited, result);
        }
    }
    visiting.remove(name);
    visited.insert(name);
}

#[cfg(test)]
mod tests {
    use super::violations;

    fn fixture(name: &str) -> String {
        match name {
            "valid" => include_str!("../fixtures/architecture/valid.json").to_owned(),
            "outside-map" => include_str!("../fixtures/architecture/outside-map.json").to_owned(),
            "cycle" => include_str!("../fixtures/architecture/cycle.json").to_owned(),
            "forbidden" => include_str!("../fixtures/architecture/forbidden.json").to_owned(),
            "adapter-leaf" => include_str!("../fixtures/architecture/adapter-leaf.json").to_owned(),
            "submission-reporting" => {
                include_str!("../fixtures/architecture/submission-reporting.json").to_owned()
            }
            _ => String::new(),
        }
    }

    #[test]
    fn eval_composes_shared_values_without_allowing_reverse_core_dependencies() {
        let mut metadata = serde_json::json!({
            "workspace_members": ["eval", "kernel"],
            "packages": [
                {"id": "eval", "name": "ocr-eval", "dependencies": [
                    {"name": "tallyline-shared-kernel", "kind": null}
                ]},
                {"id": "kernel", "name": "tallyline-shared-kernel", "dependencies": []}
            ]
        });
        assert!(violations(&metadata.to_string()).is_empty());
        metadata["packages"][1]["dependencies"] = serde_json::json!([
            {"name": "ocr-eval", "kind": null}
        ]);
        assert!(violations(&metadata.to_string()).iter().any(|item| {
            item.0
                .contains("tallyline-shared-kernel has dependency outside the context map")
        }));
    }

    #[test]
    fn accepts_context_map_fixture() {
        assert!(violations(&fixture("valid")).is_empty());
    }

    #[test]
    fn rejects_dependency_outside_context_map() {
        assert!(
            violations(&fixture("outside-map"))
                .iter()
                .any(|item| item.0.contains("outside the context map"))
        );
    }

    #[test]
    fn rejects_cycles() {
        assert!(
            violations(&fixture("cycle"))
                .iter()
                .any(|item| item.0.contains("cycle"))
        );
    }

    #[test]
    fn rejects_forbidden_external_dependencies() {
        assert!(
            violations(&fixture("forbidden"))
                .iter()
                .any(|item| item.0.contains("forbidden external dependency"))
        );
    }

    #[test]
    fn rejects_adapter_dependencies() {
        let findings = violations(&fixture("adapter-leaf"));
        assert!(
            findings
                .iter()
                .any(|item| item.0.contains("depends on adapter")),
            "{findings:?}"
        );
    }

    #[test]
    fn rejects_submission_reporting_dependency() {
        assert!(
            violations(&fixture("submission-reporting"))
                .iter()
                .any(|item| item.0.contains("submission must not depend on reporting"))
        );
    }
}
