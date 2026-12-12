// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact declaration and resolved-feature boundary for the owned-process primitive.

use serde_json::Value;
use std::collections::BTreeSet;

const REVIEW: &str = include_str!("../../supply-chain/owned-process-windows.json");

/// Checks complete target-resolved metadata against the exact owned-process Windows packet.
///
/// # Errors
/// Returns malformed graph or review evidence instead of treating absence as approval.
pub fn violations(metadata: &str, target: &str) -> Result<Vec<String>, String> {
    let graph: Value = serde_json::from_str(metadata).map_err(|error| error.to_string())?;
    let review: Value = serde_json::from_str(REVIEW).map_err(|error| error.to_string())?;
    let packages = array(&graph, "packages")?;
    let nodes = array(
        graph.get("resolve").ok_or("missing resolve graph")?,
        "nodes",
    )?;
    let workspace = strings(array(&graph, "workspace_members")?)?;
    let mut findings = Vec::new();
    let platform = check_declarations(packages, &workspace, &review, &mut findings)?;
    if !workspace.is_empty() || !nodes.is_empty() {
        check_sdk_pairs(packages, nodes, &review, target, platform, &mut findings)?;
    }
    Ok(findings)
}

fn check_declarations<'a>(
    packages: &'a [Value],
    workspace: &BTreeSet<&str>,
    review: &Value,
    findings: &mut Vec<String>,
) -> Result<Option<&'a str>, String> {
    let declared = strings(array(review, "declared_features")?)?;
    let declarations = array(review, "permitted_declarations")?;
    let mut platform = None;
    for owner in packages {
        let Some(dependencies) = owner.get("dependencies").and_then(Value::as_array) else {
            continue;
        };
        for dependency in dependencies {
            if text(dependency, "name")? != "windows-sys" {
                continue;
            }
            let features = strings(array(dependency, "features")?)?;
            if features.is_disjoint(&declared) {
                continue;
            }
            let mut permitted = false;
            for declaration in declarations {
                if declaration_matches(owner, dependency, workspace, declaration)? {
                    permitted = true;
                    break;
                }
            }
            if !permitted {
                findings.push("owned-process packet feature has an unapproved declaration owner/target/version/features".to_owned());
                continue;
            }
            if !features.contains("Win32_System_JobObjects") {
                continue;
            }
            platform = Some(text(owner, "id")?);
        }
    }
    Ok(platform)
}

fn check_sdk_pairs(
    packages: &[Value],
    nodes: &[Value],
    review: &Value,
    target: &str,
    platform: Option<&str>,
    findings: &mut Vec<String>,
) -> Result<(), String> {
    let windows = target == text(review, "target")?;
    let compatibility = review
        .get("compatibility")
        .ok_or("missing compatibility profile")?;
    let profiles = [review, compatibility];
    let mut pairs = BTreeSet::new();
    for package in packages {
        let name = text(package, "name")?;
        if !matches!(name, "windows-sys" | "windows-link") {
            continue;
        }
        let Some(node) = nodes.iter().find(|node| node["id"] == package["id"]) else {
            continue;
        };
        let version = text(package, "version")?;
        if !windows {
            findings.push(format!("unexpected {name} {version} on {target}"));
            continue;
        }
        let features = strings(array(node, "features")?)?;
        if name == "windows-link" {
            if !features.is_empty()
                || !profiles
                    .iter()
                    .any(|profile| package["version"] == profile["windows_link"])
            {
                findings.push(format!("unexpected windows-link {version} on {target}"));
            }
            continue;
        }
        let Some(profile) = profiles
            .into_iter()
            .find(|p| package["version"] == p["windows_sys"])
        else {
            if features.contains("Win32_System_JobObjects") {
                findings.push(format!("unapproved job objects on windows-sys {version}"));
            }
            continue;
        };
        let Some(link) = verified_link(packages, nodes, node, profile)? else {
            findings.push(format!(
                "windows-sys {version} has an unexpected link dependency"
            ));
            continue;
        };
        if !pairs.insert(version) || features != strings(array(profile, "resolved_features")?)? {
            findings.push(format!(
                "unexpected windows-sys {version} occurrence or features"
            ));
        }
        if package["version"] == review["windows_sys"] {
            let sdk = text(package, "id")?;
            if !sole_consumer(nodes, sdk, platform)? || !sole_consumer(nodes, link, Some(sdk))? {
                findings.push("the platform SDK has an unapproved consumer".to_owned());
            }
        }
    }
    if windows && pairs.len() != profiles.len() {
        findings.push("missing required Windows SDK pair".to_owned());
    }
    Ok(())
}

fn verified_link<'a>(
    packages: &[Value],
    nodes: &[Value],
    sdk: &'a Value,
    profile: &Value,
) -> Result<Option<&'a str>, String> {
    let [dependency] = array(sdk, "deps")? else {
        return Ok(None);
    };
    let id = text(dependency, "pkg")?;
    Ok((packages.iter().any(|package| {
        package["id"] == id
            && package["name"] == "windows-link"
            && package["version"] == profile["windows_link"]
    }) && nodes.iter().any(|node| node["id"] == id))
    .then_some(id))
}

fn sole_consumer(nodes: &[Value], dependency: &str, owner: Option<&str>) -> Result<bool, String> {
    let mut found = false;
    for node in nodes {
        for edge in array(node, "deps")? {
            if text(edge, "pkg")? == dependency {
                if Some(text(node, "id")?) != owner {
                    return Ok(false);
                }
                found = true;
            }
        }
    }
    Ok(found)
}

fn declaration_matches(
    owner: &Value,
    dependency: &Value,
    workspace: &BTreeSet<&str>,
    permitted: &Value,
) -> Result<bool, String> {
    let expected = permitted
        .get("dependency")
        .ok_or("missing permitted declaration")?;
    let fields = [
        "name",
        "source",
        "req",
        "kind",
        "rename",
        "optional",
        "uses_default_features",
        "target",
        "registry",
    ];
    Ok(owner.get("name") == permitted.get("owner")
        && owner.get("version") == permitted.get("owner_version")
        && owner.get("source") == permitted.get("owner_source")
        && permitted.get("workspace_member").and_then(Value::as_bool)
            == Some(workspace.contains(text(owner, "id")?))
        && fields
            .iter()
            .all(|field| dependency.get(field) == expected.get(field))
        && strings(array(dependency, "features")?)? == strings(array(expected, "features")?)?)
}
fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("missing owned-process metadata string {name}"))
}
fn array<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], String> {
    value
        .get(name)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("missing owned-process metadata array {name}"))
}
fn strings(values: &[Value]) -> Result<BTreeSet<&str>, String> {
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| "invalid owned-process feature".to_owned())
        })
        .collect()
}
