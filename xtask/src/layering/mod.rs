//! The layering rules: of crates, read from `cargo metadata`, and of the modules
//! that share a crate, read from their source.
//!
//! The rules are in code, not in prose, so a forbidden dependency fails
//! `cargo xtask check` ([ADR 0024](../../../docs/adr/0024-plugin-host-crate-layout.md)).

mod modules;
mod plugins;
mod rules;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::workspace_root;
use rules::{DIRECT_FORBIDDEN, FORBIDDEN, PROTOCOL_USERS};

/// Crates that depend on no other orewyn crate. `orewyn-link` knows no message
/// meaning ([ADR 0193](../../../docs/adr/0193-the-link-crate.md)).
const ALONE: [&str; 2] = ["orewyn-guest", "orewyn-link"];

/// Runs every layering check.
pub fn run() -> Result<()> {
    eprintln!("check: crate layering");
    let graph = Graph::load()?;
    let mut errors = Vec::new();
    for (name, forbidden) in FORBIDDEN {
        let reach = graph.reachable(name);
        for f in forbidden {
            if reach.contains(*f) {
                errors.push(format!("{name} must not depend on {f}, but it does"));
            }
        }
    }
    for (name, forbidden) in DIRECT_FORBIDDEN {
        for f in forbidden {
            if graph.edges.get(name).is_some_and(|d| d.contains(*f)) {
                errors.push(format!(
                    "{name} must not depend directly on {f}, but it does"
                ));
            }
        }
    }
    for name in graph.names() {
        if name != "orewyn-bench"
            && !PROTOCOL_USERS.contains(&name.as_str())
            && graph.reachable(&name).contains("orewyn-protocol")
        {
            errors.push(format!(
                "{name} depends on orewyn-protocol; only {} may",
                PROTOCOL_USERS.join(", ")
            ));
        }
    }
    for alone in ALONE {
        errors.extend(graph.alone_errors(alone));
    }
    errors.extend(modules::errors(&workspace_root())?);
    errors.extend(plugins::errors(&workspace_root())?);
    if !errors.is_empty() {
        bail!("layering rules broken:\n  {}", errors.join("\n  "));
    }
    Ok(())
}

/// The resolved dependency graph of the workspace, by package name.
struct Graph {
    workspace: BTreeSet<String>,
    edges: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    fn load() -> Result<Self> {
        let output = Command::new(env!("CARGO"))
            .current_dir(workspace_root())
            .args(["metadata", "--format-version", "1", "--locked"])
            .output()
            .context("running cargo metadata")?;
        if !output.status.success() {
            bail!(
                "cargo metadata failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let meta: Value = serde_json::from_slice(&output.stdout)?;
        let mut names = BTreeMap::new();
        for p in meta["packages"].as_array().into_iter().flatten() {
            names.insert(str_of(&p["id"]), str_of(&p["name"]));
        }
        let workspace = meta["workspace_members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| names.get(&str_of(id)).cloned())
            .collect();
        let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node in meta["resolve"]["nodes"].as_array().into_iter().flatten() {
            let Some(name) = names.get(&str_of(&node["id"])) else {
                continue;
            };
            let deps = node["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| names.get(&str_of(d)).cloned());
            edges.entry(name.clone()).or_default().extend(deps);
        }
        Ok(Self { workspace, edges })
    }

    fn names(&self) -> Vec<String> {
        self.workspace.iter().cloned().collect()
    }

    /// Every package that `name` depends on, directly or not.
    fn reachable(&self, name: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![name.to_owned()];
        while let Some(n) = todo.pop() {
            for d in self.edges.get(&n).into_iter().flatten() {
                if seen.insert(d.clone()) {
                    todo.push(d.clone());
                }
            }
        }
        seen
    }

    /// `name` depends on no other orewyn crate.
    fn alone_errors(&self, name: &str) -> Vec<String> {
        self.reachable(name)
            .into_iter()
            .filter(|d| d.starts_with("orewyn-"))
            .map(|d| format!("{name} must not depend on {d}"))
            .collect()
    }
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
