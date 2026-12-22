//! The crate layering rules, read from `cargo metadata`.
//!
//! The rules are in code, not in prose, so a forbidden dependency fails
//! `cargo xtask check` ([ADR 0024](../../../docs/adr/0024-plugin-host-crate-layout.md)).

mod plugins;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::workspace_root;

/// Crates that may depend on `loam-protocol`, directly or not.
const PROTOCOL_USERS: [&str; 8] = [
    "loam-anvil",
    // NBT only.
    "loam-upgrade",
    "loam-protocol",
    "loam-edge",
    "loam-server",
    "loam-testclient",
    "loam-sdk-test",
    "xtask",
];

/// Crates that must not depend directly on each forbidden crate. `loam-bench`
/// reaches the protocol only through `loam-testclient`
/// ([ADR 0053](../../../docs/adr/0053-the-loam-bench-crate-layout.md)).
const DIRECT_FORBIDDEN: [(&str, &[&str]); 2] = [
    (
        "loam-bench",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "loam-server",
        ],
    ),
    // The harness observes through the neutral methods of `loam-testclient`
    // ([ADR 0085](../../../docs/adr/0085-the-sdk-crate-layout-and-the-loam-crate-name.md)).
    ("loam-sdk-test", &["loam-protocol", "loam-edge"]),
];

/// The crates that a guest-side SDK crate must not reach.
pub const HOST_CRATES: [&str; 12] = [
    "loam-protocol",
    "loam-net",
    "loam-auth",
    "loam-edge",
    "loam-config",
    "loam-server",
    "loam-model",
    "loam-kernel",
    "loam-plugin",
    "loam-host",
    "loam-contracts",
    "wasmtime",
];

/// Crates that must not reach each forbidden crate, through any chain of dependencies.
const FORBIDDEN: [(&str, &[&str]); 19] = [
    // The loot engine serves the kernel, rewards and commands, so it knows none of
    // them ([ADR 0170](../../../docs/adr/0170-the-loot-crate-and-its-item-stack.md)).
    (
        "loam-loot",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-plugin",
            "loam-host",
            "wasmtime",
        ],
    ),
    ("loam-sdk", &HOST_CRATES),
    // The kit is pure: it computes and never calls the host ([ADR 0113](../../../docs/adr/0113-the-loam-kit-crate.md)).
    ("loam-kit", &HOST_CRATES),
    ("loam-sdk-macros", &HOST_CRATES),
    ("cargo-loam", &["loam-protocol", "wasmtime"]),
    (
        "loam-bench",
        &["loam-edge", "loam-kernel", "loam-host", "loam-server"],
    ),
    ("loam-model", &["loam-protocol", "wasmtime"]),
    // The chunk model is neutral and has no I/O ([ADR 0111](../../../docs/adr/0105-the-chunk-model-and-its-crate.md)).
    ("loam-world", &["loam-protocol", "wasmtime"]),
    ("loam-kernel", &["loam-protocol", "loam-edge", "wasmtime"]),
    // Advancements and statistics are neutral data ([ADR 0180](../../../docs/adr/0180-the-loam-progress-crate.md)).
    (
        "loam-progress",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "wasmtime",
        ],
    ),
    ("loam-plugin", &["loam-protocol", "wasmtime"]),
    ("loam-host", &["loam-protocol", "loam-edge"]),
    ("loam-contracts", &["loam-protocol"]),
    ("loam-config", &["loam-protocol", "wasmtime"]),
    // World rules are pure state and decisions ([ADR 0185](../../../docs/adr/0185-the-world-rules-crate.md)).
    (
        "loam-rules",
        &["loam-protocol", "loam-edge", "loam-kernel", "wasmtime"],
    ),
    ("loam-net", &["loam-edge", "loam-auth"]),
    ("loam-auth", &["loam-edge"]),
    (
        "loam-vanilla-gen",
        &["loam-protocol", "loam-edge", "loam-kernel", "wasmtime"],
    ),
    // The redstone engine sits on its own host trait, not on the kernel
    // ([ADR 0175](../../../docs/adr/0175-the-redstone-engine-is-a-crate-on-a-host-trait.md)).
    (
        "loam-redstone",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "loam-plugin",
            "wasmtime",
        ],
    ),
];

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
        if name != "loam-bench"
            && !PROTOCOL_USERS.contains(&name.as_str())
            && graph.reachable(&name).contains("loam-protocol")
        {
            errors.push(format!(
                "{name} depends on loam-protocol; only {} may",
                PROTOCOL_USERS.join(", ")
            ));
        }
    }
    errors.extend(graph.guest_errors());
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

    /// `loam-guest` depends on no other Loam crate.
    fn guest_errors(&self) -> Vec<String> {
        self.reachable("loam-guest")
            .into_iter()
            .filter(|d| d.starts_with("loam-"))
            .map(|d| format!("loam-guest must not depend on {d}"))
            .collect()
    }
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
