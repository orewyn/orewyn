//! Shared helpers for the plugin tests.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses some helpers"
)]

use std::collections::BTreeMap;

use orewyn::plugin::{ContractCatalog, Manifest, PluginId};

/// A catalog of three contracts: `t:a/api` shared, `t:b/api` and `t:c/api` exclusive.
pub struct Catalog;

impl ContractCatalog for Catalog {
    fn exclusive(&self, contract: &str) -> Option<bool> {
        match contract {
            "t:a/api" => Some(false),
            "t:b/api" | "t:c/api" => Some(true),
            _ => None,
        }
    }
}

/// A manifest with the given lines after the id and version.
pub fn manifest(id: &str, body: &str) -> Manifest {
    Manifest::parse(&format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{body}"
    ))
    .unwrap()
}

pub fn id(s: &str) -> PluginId {
    s.parse().unwrap()
}

pub fn no_off() -> BTreeMap<PluginId, String> {
    BTreeMap::new()
}
