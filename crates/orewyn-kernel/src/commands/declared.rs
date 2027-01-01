//! The named permissions that there are, from which commands and plugins take their levels.

use std::collections::BTreeMap;

use super::builtin;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Declared, Family, Registry};
use crate::kernel::worlds::permissions::operator;

impl State {
    /// Every named permission: those of the plugins, of the built-in commands and the
    /// rights of operators, each with the level that the config gives it or else its default.
    pub(crate) fn declared_permissions(&self) -> Registry {
        let mut out: BTreeMap<String, Declared> = self
            .manifests()
            .flat_map(|m| {
                let plugin = m.id.to_string();
                m.named_permissions.iter().map(move |(name, p)| {
                    let declared = Declared {
                        level: p.level,
                        description: p.description.clone(),
                        plugin: Some(plugin.clone()),
                    };
                    (name.clone(), declared)
                })
            })
            .collect();
        let built_in = builtin::ALL
            .iter()
            .filter(|b| !self.commands.absent.contains(b.name) && !self.takes_name(b.name));
        out.extend(built_in.map(|b| (b.permission(), of_orewyn(b.level, b.description))));
        out.extend(operator::ALL.map(|r| (r.name.to_owned(), of_orewyn(r.level, r.description))));
        let families = self.manifests().flat_map(|m| {
            let plugin = m.id.to_string();
            m.permission_patterns.values().map(move |pattern| {
                let family = Family {
                    pattern: pattern.clone(),
                    declared: Declared {
                        level: pattern.declared.level,
                        description: pattern.declared.description.clone(),
                        plugin: Some(plugin.clone()),
                    },
                    levels: BTreeMap::new(),
                };
                (pattern.prefix.clone(), family)
            })
        });
        let mut registry = Registry {
            families: families.collect(),
            names: out,
        };
        for (name, level) in &self.commands.permissions {
            registry.set_level(name, *level);
        }
        registry
    }
}

/// A permission that no plugin declares.
fn of_orewyn(level: u8, description: &str) -> Declared {
    Declared {
        level,
        description: description.to_owned(),
        plugin: None,
    }
}
