//! Scope and world selection: which copies of a plugin run, and where.
//!
//! A plugin runs at instance scope (one copy) or world scope (one copy in
//! each world where it is enabled). The manifest declares what the plugin
//! is safe at; the config chooses
//! ([scopes](../../../docs/design/scopes.md)).

use std::collections::BTreeMap;

use crate::error::ManifestError;
use crate::events::host_events;
use crate::id::PluginId;
use crate::manifest::{Kind, Manifest};

/// Where a plugin runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// One copy for the instance.
    Instance,
    /// One copy for each world where the plugin is enabled.
    World,
    /// One copy for each region.
    Region,
}

impl Scope {
    /// The name in manifests and in the config.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Instance => "instance",
            Self::World => "world",
            Self::Region => "region",
        }
    }

    /// Reads a scope name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "instance" => Some(Self::Instance),
            "world" => Some(Self::World),
            "region" => Some(Self::Region),
            _ => None,
        }
    }
}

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

/// `scope` and `worlds` of the config, by plugin ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeSettings {
    scopes: BTreeMap<PluginId, String>,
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

impl ScopeSettings {
    /// Builds the settings from the config entries.
    ///
    /// # Errors
    ///
    /// A key that is not a plugin ID, or a `worlds` entry with a pattern
    /// that is not allowed.
    pub fn new(
        scopes: &BTreeMap<String, String>,
        worlds: &BTreeMap<String, Vec<String>>,
    ) -> Result<Self, ManifestError> {
        let mut out = Self::default();
        for (k, v) in scopes {
            out.scopes.insert(k.parse()?, v.clone());
        }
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

    /// The scope of a plugin: its own setting, else the nearest parent's,
    /// else `instance`.
    ///
    /// # Errors
    ///
    /// The setting is not a scope.
    pub fn scope_of(&self, id: &PluginId) -> Result<Scope, String> {
        nearest(&self.scopes, id).map_or(Ok(Scope::Instance), |s| {
            Scope::parse(s).ok_or_else(|| {
                format!("scope `{s}` is not one of `instance`, `world` and `region`")
            })
        })
    }

    /// Whether the config sets a scope for the plugin or a parent of it.
    #[must_use]
    pub fn has_scope(&self, id: &PluginId) -> bool {
        nearest(&self.scopes, id).is_some()
    }

    /// Where the plugin is enabled. A foundation with no `worlds` runs in
    /// every world; an extension with none runs in the default world only.
    #[must_use]
    pub fn selection(&self, m: &Manifest, default_world: &str) -> WorldSelect {
        match (nearest(&self.worlds, &m.id), m.kind) {
            (Some(list), _) => WorldSelect::Patterns(list.clone()),
            (None, Kind::Foundation) => WorldSelect::All,
            (None, Kind::Extension) => WorldSelect::Patterns(vec![default_world.to_owned()]),
        }
    }

    /// Whether the config gives the plugin a `worlds` list.
    #[must_use]
    pub fn has_worlds(&self, id: &PluginId) -> bool {
        nearest(&self.worlds, id).is_some()
    }

    /// The `worlds` list of the plugin, if any.
    #[must_use]
    pub fn worlds_of(&self, id: &PluginId) -> Option<&[String]> {
        nearest(&self.worlds, id).map(Vec::as_slice)
    }
}

/// Whether the manifest declares that the plugin is safe at `scope`.
/// Region-safe includes world-safe, and every plugin is safe at instance scope.
#[must_use]
pub fn declares(m: &Manifest, scope: Scope) -> bool {
    let has = |s: &str| m.scaling.safe.iter().any(|x| x == s);
    match scope {
        Scope::Instance => true,
        Scope::World => has("world") || has("region"),
        Scope::Region => has("region"),
    }
}

/// Checks that a plugin may run at a scope.
///
/// # Errors
///
/// The reason, which names the plugin.
pub fn check_scope(m: &Manifest, scope: Scope) -> Result<(), String> {
    let plugin = &m.id;
    if !declares(m, scope) {
        let declared = if m.scaling.safe.is_empty() {
            "none".to_owned()
        } else {
            m.scaling.safe.join(", ")
        };
        return Err(format!(
            "{plugin} is set to `scope = \"{}\"`, but its manifest declares only: {declared}",
            scope.as_str()
        ));
    }
    if scope != Scope::Instance {
        let own = m.defines.values();
        for event in host_events().iter().chain(own).filter(|e| !e.world) {
            if m.events.contains_key(&event.id) {
                return Err(format!(
                    "{plugin} is set to `scope = \"{}\"`, but it subscribes to {}, an event that has no world",
                    scope.as_str(),
                    event.id
                ));
            }
        }
    }
    Ok(())
}
