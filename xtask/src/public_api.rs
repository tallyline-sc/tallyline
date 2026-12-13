// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Declared API boundaries of context libraries and the application entry point.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use syn::Item;
use syn::ext::IdentExt;

use crate::architecture::{self, Violation};
use crate::guard::SourceFile;
use crate::{kernel_api, rust_items, workspace};

/// Checks public context modules and the module declarations of the desktop binary.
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
    let sources: BTreeMap<_, _> = files
        .iter()
        .map(|file| (Path::new(&file.path), file))
        .collect();
    let mut findings = Vec::new();
    for (name, package) in members {
        let result = if architecture::is_core(name) {
            check_library(name, &document, package, &sources)
        } else if name == "tallyline-app" {
            target_root(&document, package, "bin", "src/main.rs")
                .and_then(|path| source_file(&sources, path))
                .and_then(check_entry)
        } else {
            continue;
        };
        if let Err(message) = result {
            findings.push(Violation(format!("{name}: {message}")));
        }
    }
    findings
}

fn target_root<'a>(
    document: &Value,
    package: &'a Value,
    kind: &str,
    file: &str,
) -> Result<&'a Path, String> {
    let root = document["workspace_root"]
        .as_str()
        .ok_or("missing workspace root")?;
    let targets = package["targets"].as_array().ok_or("missing targets")?;
    let mut matching = targets.iter().filter(|target| {
        target["kind"]
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|entry| entry == kind))
    });
    let source = matching
        .next()
        .and_then(|target| target["src_path"].as_str())
        .ok_or_else(|| format!("missing {kind} target"))?;
    let manifest = package["manifest_path"]
        .as_str()
        .ok_or("missing manifest")?;
    let folder = Path::new(manifest)
        .parent()
        .ok_or("missing package directory")?;
    if matching.next().is_some() || folder.join(file) != Path::new(source) {
        return Err(format!("expected one {kind} target at {file}"));
    }
    Path::new(source)
        .strip_prefix(root)
        .map_err(|_| "target outside workspace".to_owned())
}

fn check_entry(source: &SourceFile) -> Result<(), String> {
    let file = parse(source)?;
    for item in &file.items {
        let Item::Mod(module) = item else {
            continue;
        };
        let name = module.ident.unraw().to_string();
        let startup =
            matches!(name.as_str(), "executor" | "bootstrap") || name.ends_with("_wiring");
        if !startup || module.content.is_some() || !rust_items::unconditional_module(module) {
            return Err(format!(
                "{}: unexpected application module {name}",
                source.path
            ));
        }
    }
    Ok(())
}

fn check_library(
    name: &str,
    document: &Value,
    package: &Value,
    sources: &BTreeMap<&Path, &SourceFile>,
) -> Result<(), String> {
    let root = target_root(document, package, "lib", "src/lib.rs")?;
    check_module(sources, root, Boundary::Root)?;
    let api = check_module(sources, &root.with_file_name("api.rs"), Boundary::Api)?;
    let model = check_module(
        sources,
        &root.with_file_name("api").join("model.rs"),
        Boundary::Model,
    )?;
    if name == "tallyline-shared-kernel" {
        kernel_api::check(&api, &model)?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Boundary {
    Root,
    Api,
    Model,
}

fn check_module(
    sources: &BTreeMap<&Path, &SourceFile>,
    path: &Path,
    boundary: Boundary,
) -> Result<Vec<String>, String> {
    let source = source_file(sources, path)?;
    let file = parse(source)?;
    declared_names(&file.items, boundary).map_err(|error| format!("{}: {error}", source.path))
}

fn source_file<'a>(
    sources: &BTreeMap<&Path, &'a SourceFile>,
    path: &Path,
) -> Result<&'a SourceFile, String> {
    sources
        .get(path)
        .copied()
        .ok_or_else(|| format!("missing {}", path.display()))
}

fn parse(source: &SourceFile) -> Result<syn::File, String> {
    let file =
        syn::parse_file(&source.text).map_err(|error| format!("{}: {error}", source.path))?;
    if rust_items::conditional(&file.attrs) {
        return Err(format!("{}: conditional API boundary", source.path));
    }
    Ok(file)
}

fn declared_names(items: &[Item], boundary: Boundary) -> Result<Vec<String>, String> {
    let mut required = match boundary {
        Boundary::Root => Some("api"),
        Boundary::Api => Some("model"),
        Boundary::Model => None,
    };
    let mut names = Vec::new();
    for item in items {
        if let Item::Mod(module) = item
            && required.is_some_and(|name| rust_items::public_module(module, name))
        {
            required = None;
            continue;
        }
        let exports = rust_items::exports(item, boundary == Boundary::Api)?;
        if let Some(name) = exports.first()
            && (boundary == Boundary::Root || matches!(item, Item::Mod(_)))
        {
            return Err(format!("unexpected public export {name}"));
        }
        names.extend(exports);
    }
    if let Some(name) = required {
        return Err(format!("expected one unconditional pub mod {name}"));
    }
    Ok(names)
}
