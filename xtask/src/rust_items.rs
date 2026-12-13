// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Top-level names declared by a Rust module, without expanding macros.

use syn::ext::IdentExt;
use syn::{Attribute, Ident, Item, ItemMod, UseTree, Visibility};

pub(crate) fn public_module(module: &ItemMod, name: &str) -> bool {
    matches!(module.vis, Visibility::Public(_))
        && module.ident.unraw() == name
        && module.content.is_none()
        && unconditional_module(module)
}

pub(crate) fn unconditional_module(module: &ItemMod) -> bool {
    !conditional(&module.attrs) && !module.attrs.iter().any(|attr| attr.path().is_ident("path"))
}

pub(crate) fn conditional(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        let path = attr.path();
        path.is_ident("cfg") || path.is_ident("cfg_attr")
    })
}

pub(crate) fn exports(item: &Item, in_api: bool) -> Result<Vec<String>, String> {
    let (visibility, name) = match item {
        Item::Const(item) => (&item.vis, &item.ident),
        Item::Enum(item) => (&item.vis, &item.ident),
        Item::Fn(item) => (&item.vis, &item.sig.ident),
        Item::Mod(item) => (&item.vis, &item.ident),
        Item::Static(item) => (&item.vis, &item.ident),
        Item::Struct(item) => (&item.vis, &item.ident),
        Item::Trait(item) => (&item.vis, &item.ident),
        Item::TraitAlias(item) => (&item.vis, &item.ident),
        Item::Type(item) => (&item.vis, &item.ident),
        Item::Union(item) => (&item.vis, &item.ident),
        Item::Impl(_) => return Ok(Vec::new()),
        Item::Use(item) => {
            let mut names = Vec::new();
            if matches!(item.vis, Visibility::Public(_)) {
                imports(&item.tree, &mut Vec::new(), in_api, &mut names)?;
            }
            return Ok(names);
        }
        Item::Macro(item)
            if item.ident.is_some()
                && item.mac.path.is_ident("macro_rules")
                && !item.attrs.iter().any(|attr| {
                    attr.path().is_ident("macro_export") || attr.path().is_ident("cfg_attr")
                }) =>
        {
            return Ok(Vec::new());
        }
        Item::ExternCrate(item) if !matches!(item.vis, Visibility::Public(_)) => {
            return Ok(Vec::new());
        }
        Item::Macro(_) => return Err("unreviewable macro at an API boundary".to_owned()),
        Item::ForeignMod(_) | Item::ExternCrate(_) => {
            return Err("foreign declarations at an API boundary".to_owned());
        }
        Item::Verbatim(_) => return Err("unparsed declaration at an API boundary".to_owned()),
        _ => return Err("unrecognised declaration at an API boundary".to_owned()),
    };
    if matches!(visibility, Visibility::Public(_)) {
        Ok(vec![name.unraw().to_string()])
    } else {
        Ok(Vec::new())
    }
}

fn imports<'a>(
    tree: &'a UseTree,
    path: &mut Vec<&'a Ident>,
    in_api: bool,
    names: &mut Vec<String>,
) -> Result<(), String> {
    let (original, export) = match tree {
        UseTree::Path(segment) => {
            path.push(&segment.ident);
            imports(&segment.tree, path, in_api, names)?;
            path.pop();
            return Ok(());
        }
        UseTree::Group(group) => {
            for item in &group.items {
                imports(item, path, in_api, names)?;
            }
            return Ok(());
        }
        UseTree::Glob(_) => return Err("unbounded public glob export".to_owned()),
        UseTree::Name(item) => (&item.ident, None),
        UseTree::Rename(item) => (&item.ident, Some(&item.rename)),
    };
    let (name, prefix) = if original == "self" {
        let (name, prefix) = path.split_last().ok_or("unqualified self export")?;
        (*name, prefix)
    } else {
        (original, path.as_slice())
    };
    let exported = export.unwrap_or(name).unraw().to_string();
    if in_api && name.unraw() == "model" && local_api(prefix) {
        return Err(format!("unexpected module alias {exported}"));
    }
    names.push(exported);
    Ok(())
}

fn local_api(prefix: &[&Ident]) -> bool {
    match prefix {
        [] => true,
        [local] => local.unraw() == "self",
        [root, api] => (root.unraw() == "crate" || root.unraw() == "super") && api.unraw() == "api",
        _ => false,
    }
}
