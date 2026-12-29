//! The guest bindings of a plugin that has its own WIT
//! ([ADR-0071](../../docs/adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use wit_parser::{InterfaceId, PackageId, Resolve};

use crate::guest::world_bindings;
use crate::model::{Wit, contract_of};

/// What the plugin's world needs, besides the platform's WIT.
pub struct PluginWorld<'a> {
    /// The platform's `wit/` folder.
    pub platform: &'a Path,
    /// The WIT folders of the plugin and of the contracts it consumes.
    pub wit: &'a [PathBuf],
    /// The platform world that the plugin extends, such as `logging-plugin`.
    pub base: &'a str,
    /// Contracts that the plugin requires, `vendor:pkg/iface@1.0.0`.
    pub imports: &'a [String],
    /// Contracts that the plugin provides.
    pub exports: &'a [String],
}

/// The Rust text of the bindings of the plugin's world. `module` is the
/// path of the module that holds the text, such as `orewyn::world`.
pub fn bindings(spec: &PluginWorld<'_>, module: &str) -> Result<String> {
    let mut resolve = Resolve::default();
    let (root, _) = resolve
        .push_path(spec.platform)
        .with_context(|| format!("reading {}", spec.platform.display()))?;
    let before: Vec<PackageId> = resolve.packages.iter().map(|(id, _)| id).collect();
    for dir in spec.wit {
        resolve
            .push_path(dir)
            .with_context(|| format!("reading {}", dir.display()))?;
    }
    check_rules(&resolve, root, &before)?;
    let mut text = String::from("package orewyn-gen:plugin@0.0.0;\n\nworld plugin {\n");
    let base = versioned(&resolve, &format!("orewyn:plugin/{}", spec.base));
    let _ = writeln!(text, "  include {base};");
    for i in spec.imports {
        let _ = writeln!(text, "  import {};", versioned(&resolve, i));
    }
    for e in spec.exports {
        let _ = writeln!(text, "  export {};", versioned(&resolve, e));
    }
    text.push_str("}\n");
    let pkg = resolve
        .push_str("world.wit", &text)
        .context("the world of the plugin does not resolve; check the contracts it names")?;
    let world = resolve.select_world(&[pkg], Some("plugin"))?;
    let mut wit = Wit {
        resolve,
        contracts: Vec::new(),
        worlds: Vec::new(),
    };
    world_bindings(&mut wit, "plugin", world, module)
}

/// The rules of 0.0.2 for every interface of the plugin's packages.
fn check_rules(resolve: &Resolve, root: PackageId, platform: &[PackageId]) -> Result<()> {
    let ids: Vec<InterfaceId> = resolve.interfaces.iter().map(|(id, _)| id).collect();
    let mut problems = Vec::new();
    for id in ids {
        let own = resolve.interfaces[id]
            .package
            .is_some_and(|p| !platform.contains(&p));
        if own && let Err(e) = contract_of(resolve, id, root, false) {
            problems.push(format!("{e:#}"));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    bail!(
        "the plugin's WIT breaks the contract rules:\n  {}",
        problems.join("\n  ")
    )
}

/// `vendor:pkg/iface` as `vendor:pkg/iface@1.0.0`, with the version of the
/// package that the WIT folders hold. A name that has no package stays as it is,
/// and the resolver then says what is missing.
fn versioned(resolve: &Resolve, contract: &str) -> String {
    let Some((package, iface)) = contract.split_once('/') else {
        return contract.to_owned();
    };
    resolve
        .packages
        .iter()
        .find_map(|(_, p)| {
            let name = format!("{}:{}", p.name.namespace, p.name.name);
            (name == package).then_some(p.name.version.as_ref())?
        })
        .map_or_else(|| contract.to_owned(), |v| format!("{package}/{iface}@{v}"))
}
