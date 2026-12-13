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

pub(crate) enum Declaration<'a> {
    Name(&'a Visibility, &'a Ident, &'a [Attribute]),
    Import(&'a syn::ItemUse),
    Ignored,
    Unreviewable(&'static str),
}

pub(crate) fn declaration(item: &Item) -> Declaration<'_> {
    let (visibility, name, attrs) = match item {
        Item::Const(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Enum(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Fn(item) => (&item.vis, &item.sig.ident, &item.attrs),
        Item::Mod(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Static(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Struct(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Trait(item) => (&item.vis, &item.ident, &item.attrs),
        Item::TraitAlias(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Type(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Union(item) => (&item.vis, &item.ident, &item.attrs),
        Item::Impl(_) => return Declaration::Ignored,
        Item::Use(item) => return Declaration::Import(item),
        Item::Macro(item)
            if item.ident.is_some()
                && item.mac.path.is_ident("macro_rules")
                && !item.attrs.iter().any(|attr| {
                    attr.path().is_ident("macro_export") || attr.path().is_ident("cfg_attr")
                }) =>
        {
            return Declaration::Ignored;
        }
        Item::ExternCrate(item) if !matches!(item.vis, Visibility::Public(_)) => {
            return Declaration::Ignored;
        }
        Item::Macro(_) => {
            return Declaration::Unreviewable("unreviewable macro at an API boundary");
        }
        Item::ForeignMod(_) | Item::ExternCrate(_) => {
            return Declaration::Unreviewable("foreign declarations at an API boundary");
        }
        Item::Verbatim(_) => {
            return Declaration::Unreviewable("unparsed declaration at an API boundary");
        }
        _ => return Declaration::Unreviewable("unrecognised declaration at an API boundary"),
    };
    Declaration::Name(visibility, name, attrs)
}

pub(crate) fn exports(item: &Item, in_api: bool) -> Result<Vec<String>, String> {
    match declaration(item) {
        Declaration::Name(Visibility::Public(_), name, _) => Ok(vec![name.unraw().to_string()]),
        Declaration::Name(_, _, _) | Declaration::Ignored => Ok(Vec::new()),
        Declaration::Unreviewable(message) => Err(message.to_owned()),
        Declaration::Import(item) => {
            let mut names = Vec::new();
            if matches!(item.vis, Visibility::Public(_)) {
                for_each_import(
                    &item.tree,
                    &mut Vec::new(),
                    &mut |path, original, export| {
                        names.push(export_name(path, original, export, in_api)?);
                        Ok(())
                    },
                )?;
            }
            Ok(names)
        }
    }
}

pub(crate) fn for_each_import<'a>(
    tree: &'a UseTree,
    path: &mut Vec<&'a Ident>,
    visit: &mut impl FnMut(&[&Ident], Option<&Ident>, Option<&Ident>) -> Result<(), String>,
) -> Result<(), String> {
    match tree {
        UseTree::Path(segment) => {
            path.push(&segment.ident);
            for_each_import(&segment.tree, path, visit)?;
            path.pop();
        }
        UseTree::Group(group) => {
            for item in &group.items {
                for_each_import(item, path, visit)?;
            }
        }
        UseTree::Glob(_) => visit(path, None, None)?,
        UseTree::Name(item) => visit(path, Some(&item.ident), None)?,
        UseTree::Rename(item) => visit(path, Some(&item.ident), Some(&item.rename))?,
    }
    Ok(())
}

fn export_name(
    path: &[&Ident],
    original: Option<&Ident>,
    export: Option<&Ident>,
    in_api: bool,
) -> Result<String, String> {
    let original = original.ok_or("unbounded public glob export")?;
    let (name, prefix) = if original == "self" {
        let (name, prefix) = path.split_last().ok_or("unqualified self export")?;
        (*name, prefix)
    } else {
        (original, path)
    };
    let exported = export.unwrap_or(name).unraw().to_string();
    if in_api && name.unraw() == "model" && local_api(prefix) {
        return Err(format!("unexpected module alias {exported}"));
    }
    Ok(exported)
}

fn local_api(prefix: &[&Ident]) -> bool {
    match prefix {
        [] => true,
        [local] => local.unraw() == "self",
        [root, api] => (root.unraw() == "crate" || root.unraw() == "super") && api.unraw() == "api",
        _ => false,
    }
}
