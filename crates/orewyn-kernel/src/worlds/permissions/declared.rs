//! The named permissions that there are, as `host:permissions/read` lists them and as checks
//! look them up.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_contracts::PermissionPattern;
use orewyn_contracts::contracts::Handle;

use super::Worlds;

/// One named permission, or a family of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// The operator level that has it, after the config, or
    /// [`NO_LEVEL`](crate::model::permission::NO_LEVEL).
    pub level: u8,
    /// One line about it; empty if there is none.
    pub description: String,
    /// The plugin that declares it; `None` for one of Orewyn.
    pub plugin: Option<String>,
}

/// The permissions that a regular expression matches
/// ([ADR-3536](../../../../../docs/adr/ADR-3536-permissions-by-regular-expression.md)).
#[derive(Debug, Clone)]
pub struct Family {
    pub pattern: PermissionPattern,
    pub declared: Declared,
    /// The levels that the config gives single names of the family.
    pub levels: BTreeMap<String, u8>,
}

/// Every permission.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    pub names: BTreeMap<String, Declared>,
    /// The families by their fixed text. No fixed text starts with another.
    pub families: BTreeMap<String, Family>,
}

impl Registry {
    /// The family that holds `name`, found by the fixed text that the name starts with. No
    /// name is kept, so checks make no memory grow.
    fn family(&self, name: &str) -> Option<&Family> {
        let mut parts = name.match_indices([':', '.']);
        parts.find_map(|(at, _)| {
            let family = self.families.get(name.get(..=at)?)?;
            family.pattern.matches(name).then_some(family)
        })
    }

    /// The level of the permission `name`; `None` when there is no such permission.
    #[must_use]
    pub fn level(&self, name: &str) -> Option<u8> {
        if let Some(p) = self.names.get(name) {
            return Some(p.level);
        }
        let family = self.family(name)?;
        let own = family.levels.get(name).copied();
        Some(own.unwrap_or(family.declared.level))
    }

    /// Takes the level that the config gives a name or an expression; whether there is one.
    pub fn set_level(&mut self, name: &str, level: u8) -> bool {
        if let Some(p) = self.names.get_mut(name) {
            p.level = level;
            return true;
        }
        let mut families = self.families.values_mut();
        if let Some(f) = families.find(|f| f.pattern.expression == name) {
            f.declared.level = level;
            return true;
        }
        let Some(prefix) = self.family(name).map(|f| f.pattern.prefix.clone()) else {
            return false;
        };
        if let Some(f) = self.families.get_mut(&prefix) {
            f.levels.insert(name.to_owned(), level);
        }
        true
    }
}

/// What a player has of a family. Each value is a name without the fixed text of the family,
/// such as `90m` for `acme:deathban.90m`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Values {
    /// Whether the player has every value that neither list names.
    pub all: bool,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
    /// The expressions of plugins that can match a name of the family. A value that a list
    /// names goes before them.
    pub allowed_matching: Vec<String>,
    pub denied_matching: Vec<String>,
}

impl Worlds {
    /// Every named permission with its name, and every family with its expression, sorted;
    /// the flag says which.
    ///
    /// # Errors
    ///
    /// When the table cannot be reached.
    pub fn declared_permissions(&self) -> Result<Vec<(String, bool, Declared)>, String> {
        self.published(|registry| {
            let names = registry.names.iter();
            let families = registry.families.values();
            let mut out: Vec<_> = names
                .map(|(name, p)| (name.clone(), false, p.clone()))
                .chain(families.map(|f| (f.pattern.expression.clone(), true, f.declared.clone())))
                .collect();
            out.sort_by(|a, b| a.0.cmp(&b.0));
            out
        })
    }

    /// What a player has of the family that `expression` declares, read from what plugins
    /// and the config say about single names, never by trying values.
    ///
    /// # Errors
    ///
    /// A stale handle, or an expression that no plugin declares.
    pub fn permission_values(&self, player: Handle, expression: &str) -> Result<Values, String> {
        let (family, mut needed) = self
            .published(|registry| {
                let mut families = registry.families.values();
                let family = families.find(|f| f.pattern.expression == expression)?;
                // The names that have a level of their own.
                let plain = registry.names.iter();
                let mut needed: BTreeMap<String, u8> = plain
                    .filter(|(name, _)| family.pattern.matches(name))
                    .map(|(name, p)| (name.clone(), p.level))
                    .collect();
                needed.extend(family.levels.clone());
                Some((family.clone(), needed))
            })?
            .ok_or_else(|| format!("no plugin declares the expression `{expression}`"))?;
        self.with_client(player, |row| {
            let prefix = family.pattern.prefix.as_str();
            let level = family.declared.level;
            let unnamed = row.permissions.value_of_the_rest(prefix);
            let all = unnamed.unwrap_or(row.operator >= level);
            let mut said: BTreeSet<&str> = row.permissions.names_under(prefix).collect();
            // A `*` below the fixed text covers a part of the family.
            let part = |name: &str| name.ends_with('*') && name.len() > prefix.len() + 1;
            said.retain(|name| family.pattern.matches(name) || part(name));
            for name in said {
                needed.entry(name.to_owned()).or_insert(level);
            }
            let mut out = Values {
                all,
                ..Values::default()
            };
            let expressions: BTreeSet<_> = row.permissions.expressions_under(prefix).collect();
            for (expression, allowed) in expressions {
                let list = if allowed {
                    &mut out.allowed_matching
                } else {
                    &mut out.denied_matching
                };
                list.push(expression.to_owned());
            }
            for (name, level) in needed {
                let has = row.permissions.value(&name);
                let list = if has.unwrap_or(row.operator >= level) {
                    &mut out.allowed
                } else {
                    &mut out.denied
                };
                list.extend(name.strip_prefix(prefix).map(str::to_owned));
            }
            out
        })
    }
}
