// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source resolution for a single Rust target, using only the supplied workspace files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use syn::ext::IdentExt;
use syn::{Attribute, Expr, Ident, Item, ItemMod, Lit, Meta, Visibility};

use crate::guard::SourceFile;
use crate::rust_items::{self, Declaration};

pub(crate) type Files<'a> = BTreeMap<&'a Path, &'a SourceFile>;
pub(crate) const ROOT: &str = "crate";

#[derive(Default)]
pub(crate) struct Imports {
    pub(crate) modules: BTreeMap<String, BTreeSet<String>>,
    pub(crate) root_items: BTreeSet<String>,
}

pub(crate) fn collect(root: &Path, files: &Files<'_>) -> Result<Imports, String> {
    let mut target = Target {
        files,
        imports: Imports::default(),
        active: BTreeSet::new(),
    };
    target.file(root, ROOT, true)?;
    Ok(target.imports)
}

struct Target<'a> {
    files: &'a Files<'a>,
    imports: Imports,
    active: BTreeSet<PathBuf>,
}

impl Target<'_> {
    fn file(&mut self, path: &Path, module: &str, directory_root: bool) -> Result<(), String> {
        let source = self
            .files
            .get(path)
            .ok_or_else(|| format!("missing {}", path.display()))?;
        let file =
            syn::parse_file(&source.text).map_err(|error| format!("{}: {error}", source.path))?;
        if test_only(&file.attrs) {
            return Ok(());
        }
        if !self.active.insert(path.to_owned()) {
            return Err(format!("recursive module source {}", source.path));
        }
        let parent = path.parent().ok_or("missing source directory")?;
        let result = if directory_root || path.ends_with("mod.rs") {
            self.items(module, &file.items, parent, parent)
        } else {
            let directory = path.with_extension("");
            self.items(module, &file.items, &directory, parent)
        };
        self.active.remove(path);
        result
    }

    fn items(
        &mut self,
        module: &str,
        items: &[Item],
        directory: &Path,
        explicit_base: &Path,
    ) -> Result<(), String> {
        let mut dependencies = BTreeSet::new();
        for item in items {
            if module == ROOT
                && !matches!(item, Item::Mod(_))
                && let Declaration::Name(_, name, attrs) = rust_items::declaration(item)
                && !test_only(attrs)
            {
                self.imports.root_items.insert(name.unraw().to_string());
            }
            if let Item::Use(item) = item
                && matches!(item.vis, Visibility::Inherited)
                && !test_only(&item.attrs)
            {
                rust_items::for_each_import(&item.tree, &mut Vec::new(), &mut |path, name, _| {
                    if let Some(target) = import_path(module, path, name) {
                        dependencies.insert(target);
                    }
                    Ok(())
                })?;
            }
            if let Item::Mod(child) = item
                && !test_only(&child.attrs)
            {
                self.child(module, child, directory, explicit_base)?;
            }
        }
        self.imports
            .modules
            .entry(module.to_owned())
            .or_default()
            .extend(dependencies);
        Ok(())
    }

    fn child(
        &mut self,
        module: &str,
        child: &ItemMod,
        directory: &Path,
        explicit_base: &Path,
    ) -> Result<(), String> {
        let name = child.ident.unraw().to_string();
        let qualified = if module == ROOT {
            name.clone()
        } else {
            format!("{module}::{name}")
        };
        let explicit = explicit_path(&child.attrs)?;
        if let Some((_, nested)) = &child.content {
            let folder = module_path(directory, explicit.as_deref().unwrap_or(Path::new(&name)))?;
            self.items(&qualified, nested, &folder, &folder)
        } else if let Some(relative) = explicit {
            self.file(&module_path(explicit_base, &relative)?, &qualified, true)
        } else {
            let flat = directory.join(format!("{name}.rs"));
            let nested = directory.join(&name).join("mod.rs");
            let path = match (
                self.files.contains_key(flat.as_path()),
                self.files.contains_key(nested.as_path()),
            ) {
                (true, true) => return Err(format!("ambiguous module {qualified}")),
                (false, true) => nested,
                (_, false) => flat,
            };
            self.file(&path, &qualified, false)
        }
    }
}

fn module_path(base: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut resolved = base.to_owned();
    for component in relative.components() {
        match component {
            Component::Normal(segment) => resolved.push(segment),
            Component::CurDir => {}
            Component::ParentDir if resolved.pop() => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "module path outside workspace: {}",
                    relative.display()
                ));
            }
        }
    }
    Ok(resolved)
}

fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .parse_args::<Ident>()
                .is_ok_and(|ident| ident == "test")
    })
}

fn explicit_path(attrs: &[Attribute]) -> Result<Option<PathBuf>, String> {
    let Some(attr) = attrs.iter().find(|attr| attr.path().is_ident("path")) else {
        return Ok(None);
    };
    if let Meta::NameValue(pair) = &attr.meta
        && let Expr::Lit(value) = &pair.value
        && let Lit::Str(literal) = &value.lit
    {
        return Ok(Some(PathBuf::from(literal.value())));
    }
    Err("expected literal module path".to_owned())
}

fn import_path(module: &str, path: &[&Ident], name: Option<&Ident>) -> Option<String> {
    let (head, tail) = path.split_first()?;
    let (base, suffix) = if *head == ROOT {
        (ROOT, tail)
    } else if *head == "self" {
        (module, tail)
    } else if *head == "super" {
        let levels = path
            .iter()
            .copied()
            .take_while(|ident| *ident == "super")
            .count();
        (ancestor(module, levels)?, path.get(levels..)?)
    } else {
        return None;
    };
    let mut target = if base == ROOT {
        String::new()
    } else {
        base.to_owned()
    };
    for ident in suffix
        .iter()
        .copied()
        .chain(name)
        .filter(|ident| *ident != "self")
    {
        if !target.is_empty() {
            target.push_str("::");
        }
        target.push_str(&ident.unraw().to_string());
    }
    Some(target)
}

fn ancestor(mut module: &str, levels: usize) -> Option<&str> {
    for _ in 0..levels {
        if module == ROOT {
            return None;
        }
        module = module.rsplit_once("::").map_or(ROOT, |(parent, _)| parent);
    }
    Some(module)
}
