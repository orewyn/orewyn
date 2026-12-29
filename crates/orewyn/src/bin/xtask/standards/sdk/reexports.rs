//! What the SDK re-exports from `orewyn-shared` says which position it means by its type, as
//! the SDK's own items do.
//!
//! An item of a module that the SDK re-exports whole, such as `orewyn::chunks`, is named with
//! the path of its file.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use quote::ToTokens;
use syn::{Fields, ImplItem, Item, Signature, TraitItem, Type, UseTree, Visibility};

use super::super::sources::Source;
use super::Breach;
use super::words::LOOSE;

const SHARED: &str = "crates/orewyn-shared/src/";
/// The generated bindings.
const NOT_FOLLOWED: [&str; 1] = ["guest"];

/// The items of `orewyn-shared` that the SDK re-exports and that name a position by an array or
/// a tuple, and the re-exports that name nothing.
pub(super) fn check(
    sdk: &[&Source],
    sources: &[Source],
    found: &mut BTreeSet<Breach>,
    problems: &mut Vec<String>,
) -> Result<()> {
    let mut paths = BTreeSet::new();
    for source in sdk {
        let file =
            syn::parse_file(&source.text).with_context(|| format!("parsing {}", source.path))?;
        for item in &file.items {
            if let Item::Use(u) = item
                && matches!(u.vis, Visibility::Public(_))
            {
                flatten(&u.tree, &mut Vec::new(), &mut paths);
            }
        }
    }
    let shared: Vec<&Source> = sources
        .iter()
        .filter(|s| s.path.starts_with(SHARED) && !s.is_test() && s.is_hand_written())
        .collect();
    for path in &paths {
        let parts: Vec<&str> = path.iter().map(String::as_str).collect();
        if !NOT_FOLLOWED.contains(&parts.join("::").as_str()) {
            follow(&parts, &shared, found, problems)?;
        }
    }
    Ok(())
}

/// Every path under `orewyn_shared` that a `use` tree names.
fn flatten(tree: &UseTree, prefix: &mut Vec<String>, out: &mut BTreeSet<Vec<String>>) {
    let mut leaf = |name: String, prefix: &[String]| {
        if let Some((root, rest)) = prefix.split_first()
            && root == "orewyn_shared"
        {
            out.insert(rest.iter().cloned().chain([name]).collect());
        }
    };
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => leaf(n.ident.to_string(), prefix),
        UseTree::Rename(r) => leaf(r.ident.to_string(), prefix),
        UseTree::Glob(_) => leaf("*".to_owned(), prefix),
        UseTree::Group(g) => g.items.iter().for_each(|t| flatten(t, prefix, out)),
    }
}

/// Checks what one path names: every item of a module, or the items of one name.
fn follow(
    path: &[&str],
    shared: &[&Source],
    found: &mut BTreeSet<Breach>,
    problems: &mut Vec<String>,
) -> Result<()> {
    let whole = under(path, shared);
    let (files, wanted) = match path.split_last() {
        Some((name, module)) if whole.is_empty() => (under(module, shared), Some(*name)),
        _ => (whole, None),
    };
    let mut named = false;
    for source in files {
        let file =
            syn::parse_file(&source.text).with_context(|| format!("parsing {}", source.path))?;
        let mut loose = Vec::new();
        named |= items(&file.items, wanted, &mut loose);
        let module = wanted.map_or_else(|| module_of(source), |_| String::new());
        found.extend(
            loose
                .into_iter()
                .map(|item| (format!("{module}{item}"), "position".to_owned())),
        );
    }
    if !named && wanted != Some("*") {
        problems.push(format!(
            "orewyn-sdk: no item of orewyn-shared is `{}`",
            path.join("::")
        ));
    }
    Ok(())
}

/// The module path of a file, with a `::` behind it.
fn module_of(source: &Source) -> String {
    let path = source.path.strip_prefix(SHARED).unwrap_or(&source.path);
    let path = path.strip_suffix(".rs").unwrap_or(path);
    let path = path.strip_suffix("/mod").unwrap_or(path);
    format!("{}::", path.replace('/', "::"))
}

/// The files of the module at `path`, its submodules too.
fn under<'a>(path: &[&str], shared: &[&'a Source]) -> Vec<&'a Source> {
    let module = path.join("/");
    let (file, folder) = (format!("{SHARED}{module}.rs"), format!("{SHARED}{module}/"));
    shared
        .iter()
        .copied()
        .filter(|s| s.path == file || s.path.starts_with(&folder))
        .collect()
}

/// Adds to `loose` the public items called `wanted`, or all of them, that hold an array
/// position. Returns whether there is an item of the name.
fn items(list: &[Item], wanted: Option<&str>, loose: &mut Vec<String>) -> bool {
    let mut found = false;
    for item in list {
        let name = match item {
            Item::Struct(s) => s.ident.to_string(),
            Item::Enum(e) => e.ident.to_string(),
            Item::Fn(f) => f.sig.ident.to_string(),
            Item::Const(c) => c.ident.to_string(),
            Item::Type(t) => t.ident.to_string(),
            Item::Trait(t) => t.ident.to_string(),
            Item::Mod(m) if m.ident != "tests" => {
                let inner = m.content.as_ref().map_or(&[][..], |(_, items)| items);
                found |= items(inner, wanted, loose);
                continue;
            }
            Item::Impl(i) if i.trait_.is_none() => {
                let owner = i.self_ty.to_token_stream().to_string();
                let owner = owner.split(' ').next().unwrap_or_default();
                if wanted.is_none_or(|w| w == owner) {
                    methods(owner, &i.items, loose);
                }
                continue;
            }
            _ => continue,
        };
        if wanted.is_none_or(|w| w == name) {
            found = true;
            item_positions(item, &name, loose);
        }
    }
    found
}

fn item_positions(item: &Item, name: &str, loose: &mut Vec<String>) {
    match item {
        Item::Struct(s) if matches!(s.vis, Visibility::Public(_)) => {
            for f in s
                .fields
                .iter()
                .filter(|f| matches!(f.vis, Visibility::Public(_)))
            {
                let field = f
                    .ident
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string);
                named(&format!("{name}::{field}"), &f.ty, loose);
            }
        }
        Item::Enum(e) if matches!(e.vis, Visibility::Public(_)) => {
            for v in &e.variants {
                let fields = match &v.fields {
                    Fields::Unit => continue,
                    fields => fields.iter(),
                };
                fields.for_each(|f| named(&format!("{name}::{}", v.ident), &f.ty, loose));
            }
        }
        Item::Fn(f) if matches!(f.vis, Visibility::Public(_)) => signature(name, &f.sig, loose),
        Item::Type(t) if matches!(t.vis, Visibility::Public(_)) => named(name, &t.ty, loose),
        Item::Trait(t) if matches!(t.vis, Visibility::Public(_)) => {
            for item in &t.items {
                if let TraitItem::Fn(f) = item {
                    signature(&format!("{name}::{}", f.sig.ident), &f.sig, loose);
                }
            }
        }
        _ => {}
    }
}

fn methods(owner: &str, list: &[ImplItem], loose: &mut Vec<String>) {
    for item in list {
        if let ImplItem::Fn(f) = item
            && matches!(f.vis, Visibility::Public(_))
        {
            signature(&format!("{owner}::{}", f.sig.ident), &f.sig, loose);
        }
    }
}

fn signature(of: &str, sig: &Signature, loose: &mut Vec<String>) {
    let text = sig.to_token_stream().to_string();
    if LOOSE.iter().any(|l| text.contains(l)) {
        loose.push(of.to_owned());
    }
}

fn named(of: &str, ty: &Type, loose: &mut Vec<String>) {
    let text = ty.to_token_stream().to_string();
    if LOOSE.iter().any(|l| text.contains(l)) {
        loose.push(of.to_owned());
    }
}

#[cfg(test)]
mod tests;
