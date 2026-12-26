//! World selection: the worlds where each plugin is enabled. A plugin runs as one copy on
//! an instance; the `worlds` list of the config says which worlds it sees.

use std::collections::BTreeMap;

use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

/// Whether a pattern of the `worlds` list is valid: a world ID, or a prefix
/// of one followed by `*`. No other syntax.
#[must_use]
pub fn valid_pattern(p: &str) -> bool {
    let body = p.strip_suffix('*').unwrap_or(p);
    !body.contains('*') && !body.is_empty() && !body.contains(char::is_whitespace)
}

/// Whether `world` matches one entry of a `worlds` list.
#[must_use]
pub fn world_matches(pattern: &str, world: &str) -> bool {
    pattern
        .strip_suffix('*')
        .map_or_else(|| pattern == world, |prefix| world.starts_with(prefix))
}

/// The worlds where a plugin is enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldSelect {
    /// Every world.
    All,
    /// The worlds that match one of the entries.
    Patterns(Vec<String>),
}

impl WorldSelect {
    /// Whether the plugin is enabled in this world.
    #[must_use]
    pub fn selects(&self, world: &str) -> bool {
        match self {
            Self::All => true,
            Self::Patterns(list) => list.iter().any(|p| world_matches(p, world)),
        }
    }
}

/// `worlds` of the config, by plugin ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldLists {
    worlds: BTreeMap<PluginId, Vec<String>>,
}

fn nearest<'a, T>(map: &'a BTreeMap<PluginId, T>, id: &PluginId) -> Option<&'a T> {
    let mut at = Some(id.clone());
    while let Some(current) = at {
        if let Some(v) = map.get(&current) {
            return Some(v);
        }
        at = current.parent();
    }
    None
}

impl WorldLists {
    /// Builds the lists from the config entries.
    ///
    /// # Errors
    ///
    /// A key that is not a plugin ID, or a `worlds` entry with a pattern
    /// that is not allowed.
    pub fn new(worlds: &BTreeMap<String, Vec<String>>) -> Result<Self, ManifestError> {
        let mut out = Self::default();
        for (k, list) in worlds {
            if let Some(p) = list.iter().find(|p| !valid_pattern(p)) {
                return Err(ManifestError::Invalid {
                    plugin: k.clone(),
                    reason: format!(
                        "the `worlds` entry `{p}` is not allowed: use a world ID, or a prefix with `*` at the end"
                    ),
                });
            }
            out.worlds.insert(k.parse()?, list.clone());
        }
        Ok(out)
    }

    /// Where the plugin is enabled. A foundation with no `worlds` runs in
    /// every world; an extension with none runs in the default world only.
    #[must_use]
    pub fn selection(&self, m: &Manifest, default_world: &str) -> WorldSelect {
        match nearest(&self.worlds, &m.id) {
            Some(list) => WorldSelect::Patterns(list.clone()),
            None if m.kind.is_foundation() => WorldSelect::All,
            None => WorldSelect::Patterns(vec![default_world.to_owned()]),
        }
    }

    /// The `worlds` list of the plugin, if any.
    #[must_use]
    pub fn worlds_of(&self, id: &PluginId) -> Option<&[String]> {
        nearest(&self.worlds, id).map(Vec::as_slice)
    }
}
