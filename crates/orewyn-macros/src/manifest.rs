//! Reads `orewyn.toml` of the crate that the macro runs in.

use std::fs;
use std::path::PathBuf;

use proc_macro2::Span;
use syn::Error;

/// The manifest of a crate: its `[[plugin]]` tables.
pub struct Manifest {
    /// The absolute path, for `include_str!`.
    pub path: PathBuf,
    plugins: Vec<toml::Table>,
}

fn fail<T>(message: String) -> Result<T, Error> {
    Err(Error::new(Span::call_site(), message))
}

impl Manifest {
    /// Reads and parses `orewyn.toml` next to the `Cargo.toml` of the crate.
    pub fn load() -> Result<Self, Error> {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let mut path = PathBuf::from(dir).join("orewyn.toml");
        // The compile-fail tests of the SDK have no manifest of their own.
        if !path.exists()
            && let Some(fallback) = std::env::var_os("OREWYN_MANIFEST")
        {
            path = PathBuf::from(fallback);
        }
        let text = fs::read_to_string(&path)
            .or_else(|e| fail(format!("cannot read {}: {e}", path.display())))?;
        let doc: toml::Table = match toml::from_str(&text) {
            Ok(d) => d,
            Err(e) => {
                let line = e.span().map_or(0, |s| {
                    text.get(..s.start)
                        .map_or(0, |t| t.matches('\n').count() + 1)
                });
                return fail(format!("orewyn.toml:{line}: {}", e.message()));
            }
        };
        let plugins = match doc.get("plugin") {
            Some(toml::Value::Array(a)) => a
                .iter()
                .filter_map(|v| v.as_table().cloned())
                .collect::<Vec<_>>(),
            _ => return fail("orewyn.toml needs at least one [[plugin]] table".to_owned()),
        };
        if plugins.is_empty() {
            return fail("orewyn.toml needs at least one [[plugin]] table".to_owned());
        }
        Ok(Self { path, plugins })
    }

    /// The plugin table with this ID, or the only one when `id` is `None`.
    pub fn plugin(&self, id: Option<&str>) -> Result<&toml::Table, Error> {
        match id {
            Some(id) => self
                .plugins
                .iter()
                .find(|p| p.get("id").and_then(toml::Value::as_str) == Some(id))
                .map_or_else(|| fail(format!("orewyn.toml has no [[plugin]] with id = \"{id}\"")), Ok),
            None if self.plugins.len() == 1 => Ok(&self.plugins[0]),
            None => fail(
                "orewyn.toml has several plugins: name the plugin, as in #[orewyn::plugin(id = \"acme:shop\")]"
                    .to_owned(),
            ),
        }
    }

    /// Every plugin table.
    pub fn all(&self) -> &[toml::Table] {
        &self.plugins
    }
}

fn keys(table: &toml::Table, name: &str) -> Vec<String> {
    table
        .get(name)
        .and_then(toml::Value::as_table)
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default()
}

/// The ID of a plugin table.
pub fn id_of(plugin: &toml::Table) -> String {
    plugin
        .get("id")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The events that the plugin subscribes to. The `[events]` table holds the
/// subscriptions and `defines` (events that the plugin defines).
pub fn subscribed(plugin: &toml::Table) -> Vec<String> {
    keys(plugin, "events")
        .into_iter()
        .filter(|k| k != "defines")
        .collect()
}

/// The contracts that the plugin requires or lists as optional.
pub fn required(plugin: &toml::Table) -> Vec<String> {
    let mut all = keys(plugin, "requires");
    all.extend(keys(plugin, "optional"));
    all
}

/// The contracts that the plugin provides.
pub fn provided(plugin: &toml::Table) -> Vec<String> {
    keys(plugin, "provides")
}

/// The components that the queries of the plugin read.
pub fn reads(plugin: &toml::Table) -> Vec<String> {
    let mut out = Vec::new();
    let queries = plugin.get("queries").and_then(toml::Value::as_table);
    for q in queries.into_iter().flat_map(toml::map::Map::values) {
        let read = q.get("read").and_then(toml::Value::as_array);
        for c in read.into_iter().flatten().filter_map(toml::Value::as_str) {
            if !out.iter().any(|o: &String| o == c) {
                out.push(c.to_owned());
            }
        }
    }
    out
}
