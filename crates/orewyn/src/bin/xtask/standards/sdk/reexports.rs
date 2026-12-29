//! What the SDK re-exports from `orewyn-shared` says which position it means by its type, as
//! the SDK's own items do.
//!
//! `orewyn::chunks`, the chunk model that the SDK re-exports whole, is not followed. It has its
//! own issue, #2506.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use quote::ToTokens;
use syn::{Fields, ImplItem, Item, Signature, TraitItem, Type, UseTree, Visibility};

use super::super::sources::Source;
use super::words::LOOSE;

const SHARED: &str = "crates/orewyn-shared/src/";
/// What the SDK renames to `orewyn::chunks`, and the generated bindings.
const NOT_FOLLOWED: [&[&str]; 2] = [&["world"], &["guest"]];

/// The items of `orewyn-shared` that the SDK re-exports and that name a position by an array or
/// a tuple, and the re-exports that name nothing.
pub(super) fn check(sdk: &[&Source], sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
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
        if !NOT_FOLLOWED.contains(&parts.as_slice()) {
            follow(&parts, &shared, problems)?;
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
fn follow(path: &[&str], shared: &[&Source], problems: &mut Vec<String>) -> Result<()> {
    let whole = under(path, shared);
    let (files, wanted) = match path.split_last() {
        Some((name, module)) if whole.is_empty() => (under(module, shared), Some(*name)),
        _ => (whole, None),
    };
    let mut found = false;
    for source in files {
        let file =
            syn::parse_file(&source.text).with_context(|| format!("parsing {}", source.path))?;
        let mut loose = Vec::new();
        found |= items(&file.items, wanted, &mut loose);
        problems.extend(loose.into_iter().map(|item| {
            format!(
                "{}: the SDK re-exports `{item}`, which names a position by an array: use \
                 `BlockPos`, `ChunkPos`, `Vec3` or `Rotation` (docs/design/coding-standards.md)",
                source.path
            )
        }));
    }
    if !found && wanted != Some("*") {
        problems.push(format!(
            "orewyn-sdk: no item of orewyn-shared is `{}`",
            path.join("::")
        ));
    }
    Ok(())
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
mod tests {
    use super::*;

    fn source(path: &str, text: &str) -> Source {
        Source {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_re_export_is_followed_to_its_array_positions() {
        let sdk = source(
            "crates/orewyn-sdk/src/lib.rs",
            "pub use orewyn_shared::nbt;
             pub use orewyn_shared::world::rays::{Ray, Gone};
             pub use orewyn_shared::world as chunks;",
        );
        let shared = [
            source(
                "crates/orewyn-shared/src/nbt.rs",
                "pub fn write(at: [i32; 3]) {} fn private(at: [i32; 3]) {}",
            ),
            source(
                "crates/orewyn-shared/src/world/rays/mod.rs",
                "pub struct Ray { pub from: Vec<[f64; 3]>, to: [f64; 3] }
                 impl Ray { pub fn new(at: Vec3) -> (f32, f32) {} }
                 pub struct Hit { pub at: [i32; 3] }",
            ),
        ];
        let mut problems = Vec::new();
        check(&[&sdk], &shared, &mut problems).unwrap();
        let named: Vec<&str> = problems
            .iter()
            .filter_map(|p| p.split('`').nth(1))
            .collect();
        assert_eq!(
            named,
            ["write", "world::rays::Gone", "Ray::from", "Ray::new"]
        );
    }
}
