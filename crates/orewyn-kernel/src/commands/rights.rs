//! What a sender may run: its operator level, what plugins allow and deny to it, and what
//! the instance gives the line
//! ([ADR-3528](../../../../docs/adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).

use std::sync::Arc;

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::permissions::operator::Right;
use crate::kernel::worlds::{PermissionEntries, PlayerPermissions};
use crate::model::command::{CommandSpec, PROXY_COMMANDS, ProxySaid};

/// A command of a plugin and the named permission that it needs.
#[derive(Debug, Clone)]
pub(crate) struct PluginCommand {
    pub(super) permission: String,
    pub(super) spec: CommandSpec,
}

/// What decides whether a sender may run a command.
#[derive(Debug, Clone)]
pub(super) struct Rights {
    /// The operator level of the source.
    pub level: u8,
    /// The level up to which the line runs whatever the player may.
    pub given: Option<u8>,
    /// What plugins allow and deny to the player who sent it.
    pub entries: Option<Arc<PlayerPermissions>>,
}

impl Rights {
    /// Those of a level alone.
    pub(super) const fn of_level(level: u8) -> Self {
        Self {
            level,
            given: None,
            entries: None,
        }
    }

    /// Whether they reach a command of the level `needed` and this permission.
    pub(super) fn reach(&self, needed: u8, permission: Option<&str>) -> bool {
        if self.given.is_some_and(|given| needed <= given) {
            return true;
        }
        let entries = self.entries.as_ref();
        if entries.is_some_and(|e| !e.waits().is_empty()) {
            return false;
        }
        let said = entries.and_then(|e| e.value(permission?));
        said.unwrap_or(needed <= self.level)
    }

    /// Whether the two reach the same commands. Entries that changed are another `Arc`.
    pub(super) fn same(&self, other: &Self) -> bool {
        let entries = match (&self.entries, &other.entries) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        entries && (self.level, self.given) == (other.level, other.given)
    }
}

impl State {
    /// Whether a player has a right of operators.
    pub(crate) fn player_may(&self, player: EntityId, right: Right) -> bool {
        let rights = Rights {
            level: self.level_of(player),
            given: None,
            entries: self.entries_of(player),
        };
        self.has(&rights, right)
    }

    /// Whether a line has a right of operators, by its sender or by what the instance gives it.
    pub(super) fn source_may(&self, by: &Source, right: Right) -> bool {
        let rights = Rights {
            level: by.rank(),
            given: by.given,
            entries: by.player.and_then(|p| self.entries_of(p)),
        };
        self.has(&rights, right)
    }

    fn has(&self, rights: &Rights, right: Right) -> bool {
        let set = self.commands.permissions.get(right.name);
        rights.reach(set.copied().unwrap_or(right.level), Some(right.name))
    }

    /// What plugins allow and deny to a player of the proxy's own commands, by name. One
    /// that no plugin says anything about is not in it.
    pub(super) fn said_of_proxys(&self, player: EntityId) -> ProxySaid {
        let Some(entries) = self.entries_of(player) else {
            return ProxySaid::new();
        };
        let waits = !entries.waits().is_empty();
        let said = PROXY_COMMANDS.into_iter().filter_map(|name| {
            let permission = format!("orewyn:command.{name}");
            let may = if waits {
                Some(false)
            } else {
                entries.value(&permission)
            };
            Some((name.to_owned(), may?))
        });
        said.collect()
    }

    /// What plugins allow and deny to a player; `None` when no plugin said anything.
    fn entries_of(&self, player: EntityId) -> Option<Arc<PlayerPermissions>> {
        let entries = self
            .worlds
            .with_row(player, |r| Arc::clone(&r.permissions))?;
        (!entries.is_empty()).then_some(entries)
    }

    /// The commands that `by` may run.
    pub(super) fn specs_of(&self, by: &Source) -> Arc<[CommandSpec]> {
        let sender = by.player.and_then(|p| Some((p, self.entries_of(p)?)));
        let Some((player, entries)) = sender else {
            // The lines of a function share the commands of their level.
            return match &self.functions.specs {
                Some((level, specs)) if *level == by.level => Arc::clone(specs),
                _ => self.specs(by.rank()),
            };
        };
        let rights = Rights {
            level: by.level,
            given: by.given,
            entries: Some(entries),
        };
        self.spec_tables
            .of_player(player, rights, |rights| self.build_specs(rights))
    }

    /// Takes what a plugin allows and denies to a player from now on, in place of what it
    /// said before.
    pub(crate) fn permissions_asked(&mut self, player: EntityId, entries: PermissionEntries) {
        let plugin = self.asked.by.clone();
        let mut changed = false;
        self.worlds.set_client(player, |r| {
            changed = Arc::make_mut(&mut r.permissions).set(&plugin, entries);
        });
        if changed {
            tracing::info!(
                plugin.id = %plugin,
                user.name = %self.player_name(player),
                "a plugin changes the permissions of a player"
            );
            self.send_tree(player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::worlds::permissions::Expressions;

    fn rights(level: u8, given: Option<u8>, allow: &str, deny: &str) -> Rights {
        let mut entries = PlayerPermissions::default();
        let compiled = Expressions::default();
        let said = PermissionEntries::read([allow, deny], ["", ""], &compiled);
        entries.set("test:p", said.unwrap());
        Rights {
            level,
            given,
            entries: Some(Arc::new(entries)),
        }
    }

    #[test]
    fn an_entry_goes_before_the_operator_level() {
        let warp = Some("a:warp");
        assert!(rights(0, None, "a:warp", "").reach(4, warp));
        assert!(!rights(4, None, "", "a:warp").reach(2, warp));
        assert!(!rights(4, None, "", "a:warp").reach(0, warp));
        assert!(rights(2, None, "", "a:warp").reach(2, Some("a:kit")));
        assert!(!rights(1, None, "a:warp", "").reach(2, None));
    }

    #[test]
    fn what_the_instance_gives_goes_before_an_entry_up_to_its_level() {
        let denied = rights(4, Some(2), "", "a:warp");
        assert!(denied.reach(2, Some("a:warp")));
        assert!(!denied.reach(3, Some("a:warp")));
        assert!(denied.reach(3, Some("a:kit")));
    }
}
