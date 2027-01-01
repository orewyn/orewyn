//! The commands that a sender may run: the built-in ones and those of plugins.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::rights::{PluginCommand, Rights};
use super::{CONSOLE_LEVEL, Source, builtin};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::Declared;
use crate::kernel::worlds::permissions::operator;
use crate::model::command::CommandSpec;
use orewyn_contracts::Manifest;

/// The commands that a player with these rights may run.
type PlayerTable = (Rights, Arc<[CommandSpec]>);

/// The command table of each level, built when first asked for. Building it parses
/// every syntax, and a client asks for it with every packet that completes a line.
#[derive(Debug, Default)]
pub(crate) struct SpecTables {
    levels: [OnceLock<Arc<[CommandSpec]>>; CONSOLE_LEVEL as usize + 1],
    /// The last table of each player to whom plugins allow or deny something.
    players: Mutex<BTreeMap<EntityId, PlayerTable>>,
}

impl SpecTables {
    /// The table of a level; a level over the console's is the console's.
    fn get(&self, level: u8, build: impl FnOnce(u8) -> Vec<CommandSpec>) -> Arc<[CommandSpec]> {
        let level = level.min(CONSOLE_LEVEL);
        let table = &self.levels[usize::from(level)];
        Arc::clone(table.get_or_init(|| build(level).into()))
    }

    /// The table of a player with these rights.
    pub(super) fn of_player(
        &self,
        player: EntityId,
        rights: Rights,
        build: impl FnOnce(&Rights) -> Vec<CommandSpec>,
    ) -> Arc<[CommandSpec]> {
        let mut players = self.players.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((of, table)) = players.get(&player)
            && of.same(&rights)
        {
            return Arc::clone(table);
        }
        let table: Arc<[CommandSpec]> = build(&rights).into();
        players.insert(player, (rights, Arc::clone(&table)));
        table
    }

    /// Drops the table of a player who left.
    pub(crate) fn forget(&mut self, player: EntityId) {
        let players = self.players.get_mut();
        players
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&player);
    }
}

impl State {
    pub(super) fn manifests(&self) -> impl Iterator<Item = &Manifest> {
        self.slots.iter().map(|s| &*s.manifest)
    }

    /// Every named permission: those of the plugins, of the built-in commands and the
    /// rights of operators, each with the level that the config gives it or else its default.
    pub(crate) fn declared_permissions(&self) -> BTreeMap<String, Declared> {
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
        for (name, level) in &self.commands.permissions {
            if let Some(p) = out.get_mut(name) {
                p.level = *level;
            }
        }
        out
    }

    /// Whether a plugin takes the name of a command.
    fn takes_name(&self, name: &str) -> bool {
        self.manifests().any(|m| m.commands.contains_key(name))
    }

    /// The other names of the built-in command that a plugin's `name` replaces, but those
    /// that a plugin takes.
    fn aliases_of(&self, name: &str) -> Vec<String> {
        let replaced = builtin::ALL.iter().find(|b| b.name == name);
        let aliases = replaced.map_or_else(Vec::new, |b| b.spec().aliases);
        aliases
            .into_iter()
            .filter(|a| !self.takes_name(a) && !self.off(a))
            .collect()
    }

    /// Whether the admin turned off the commands of a name.
    fn off(&self, name: &str) -> bool {
        self.commands.disabled.contains(name)
    }

    /// Publishes the commands for the first time, and says which names of
    /// `commands.disabled` and `commands.permissions` nothing has.
    pub(crate) fn start_commands(&mut self) {
        self.publish_commands();
        let built_in = |name: &str| builtin::ALL.iter().any(|b| b.spec().is_called(name));
        let of_plugin = |name: &str| {
            self.manifests().any(|m| {
                let mut ways = m.commands.values().flat_map(|c| &c.syntaxes);
                m.commands.contains_key(name) || ways.any(|s| s.alias_of.as_deref() == Some(name))
            })
        };
        let disabled = self.commands.disabled.iter();
        for name in disabled.filter(|n| !built_in(n) && !of_plugin(n)) {
            tracing::warn!(
                minecraft.command.name = name.as_str(),
                "commands.disabled names no command"
            );
        }
        let known = self.declared_permissions();
        let set = self.commands.permissions.keys();
        for name in set.filter(|n| !known.contains_key(*n)) {
            tracing::warn!(
                minecraft.command.permission = name.as_str(),
                "commands.permissions names no permission"
            );
        }
    }

    /// The commands that plugins add: one spec for each syntax, with the
    /// level that its sender needs now.
    pub(super) fn plugin_specs(&self) -> Vec<PluginCommand> {
        let declared = self.declared_permissions();
        let mut out = Vec::new();
        for m in self.manifests() {
            for (name, c) in &m.commands {
                // An alias goes with the name it stands for.
                let on = c.syntaxes.iter().filter(|s| {
                    !self.off(name) && !s.alias_of.as_ref().is_some_and(|of| self.off(of))
                });
                for s in on {
                    // An open way stays so beside one for operators, unless the config says.
                    let needed = if s.open {
                        self.commands.permissions.get(&s.permission).copied()
                    } else {
                        declared.get(&s.permission).map(|p| p.level)
                    };
                    let needed = needed.unwrap_or(if s.open { 0 } else { CONSOLE_LEVEL });
                    out.push(PluginCommand {
                        permission: s.permission.clone(),
                        spec: CommandSpec {
                            name: name.clone(),
                            aliases: self.aliases_of(name),
                            level: needed,
                            description: c.description.clone(),
                            syntaxes: vec![s.syntax.clone()],
                        },
                    });
                }
            }
        }
        out
    }

    /// The commands that a level alone may run, by name, each with the
    /// syntaxes that the level allows.
    pub(crate) fn specs(&self, level: u8) -> Arc<[CommandSpec]> {
        self.spec_tables
            .get(level, |level| self.build_specs(&Rights::of_level(level)))
    }

    /// The commands that a sender may run. Without a player, the syntaxes that
    /// need one are left out, and so are the commands that have no other.
    pub(super) fn runnable(&self, by: &Source, player: bool) -> Vec<CommandSpec> {
        let mut specs = self.specs_of(by).to_vec();
        if !player {
            specs.retain_mut(|s| {
                let name = s.name.clone();
                s.syntaxes.retain(|x| !self.needs_player(&name, x));
                !s.syntaxes.is_empty()
            });
        }
        specs
    }

    pub(super) fn build_specs(&self, rights: &Rights) -> Vec<CommandSpec> {
        let builtins = builtin::ALL
            .iter()
            .filter(|b| !self.off(b.name) && !self.commands.absent.contains(b.name))
            .filter(|b| !self.plugin_commands.iter().any(|c| c.spec.name == b.name))
            .filter_map(|b| {
                let level = b.level_in(&self.commands.permissions);
                let reached = rights.reach(level, Some(&b.permission()));
                reached.then_some((b, level))
            })
            .map(|(b, level)| {
                let mut spec = b.spec();
                spec.level = level;
                spec.aliases.retain(|a| {
                    !self.off(a) && !self.plugin_commands.iter().any(|c| c.spec.name == *a)
                });
                spec
            });
        let mut out: Vec<CommandSpec> = builtins
            .chain(
                self.plugin_commands
                    .iter()
                    .filter(|c| rights.reach(c.spec.level, Some(&c.permission)))
                    .map(|c| c.spec.clone()),
            )
            .collect();
        // Stable, so the syntaxes of a command keep their order.
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out.dedup_by(|next, first| {
            let same = next.name == first.name;
            if same {
                first.syntaxes.append(&mut next.syntaxes);
            }
            same
        });
        out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_a_level_is_built_once() {
        let tables = SpecTables::default();
        let mut built = Vec::new();
        for level in [0, 0, 2, 0, 2, CONSOLE_LEVEL, u8::MAX] {
            tables.get(level, |level| {
                built.push(level);
                Vec::new()
            });
        }
        assert_eq!(built, [0, 2, CONSOLE_LEVEL]);
    }
}
